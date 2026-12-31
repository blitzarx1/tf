//! The egui app: the graph in the middle, the details of a task in a panel on the right.
//!
//! A card is in one of four states (`model::Look`): focused, selected, lit (the normal one) or
//! faded. A click on a task selects it, a click on the background clears the selection and goes to
//! the base; a click
//! on a task named in a bar (of a session card on the left; in the details on the right, a task
//! it is linked to or a picked one), or a click of the middle button on a card, focuses the
//! task: it is selected, its card and its whole cones go up to a layer of their own above the
//! graph (`lift`), and the view flies to it (`focus`). A focus, a search and a filter each open a level
//! that works only with the tasks of the level below (`levels`); each open level is a layer. A click on a session card does it with
//! all its tasks at once, and a hover of it gives them the look of a selection. What an agent
//! proposes and asks in plan mode is a card with a dashed border among the others
//! (`model::with_plans`): no task yet, but selected, focused and searched as one.
//! What is lit while the rest is faded: the highlight sent by the cli (`set_highlight`) while it
//! is not empty, else the whole cones of what is selected, focused or hovered, whatever the
//! filters say, else the filtered set (what the search and the chips let through). No filter hides a
//! task. A selection is transient: a change of
//! any filter drops it (`drop_picks`) and closes no level; a task picked after it is drawn and has its own look
//! whatever the filters say. In the details the tags and the paths of the
//! task are chips, as on its card: a click on one opens a level of it, and drops the selection. The tabs `tasks` and `areas` draw the tasks in their
//! layout; the tab `tags` draws the graph of the tags of the filtered set (`tags`), with a graph,
//! a selection and a hover of its own, and leaves the ones of the tasks as they are. The page only draws: the tasks to show and their order come from the cli.
//!
//! The layout is the owner's (`layout`): the place of every card, the zoom and the pan of each
//! tab are kept as the owner left them and stored by the server. The page lays the cards out by
//! itself, and fits the view, only for the first picture of a tab and when the owner asks: space,
//! the `fit` box, `r`, `reset`, `restart`, the sliders that change the geometry of the tree, and
//! a focus, which moves the view and no card.
//! A change of tab, an update of the data, a filter and a replay move no card and no view.

use crate::areas;
use crate::card;
use crate::focus::{self, Flight, Frame};
use crate::layout::{self, Layout, Outbox};
use crate::levels::{self, Cone, Cut, Levels};
use crate::lift::{self, Motion, Spot};
use crate::memory;
use crate::model::{self, Facet, Input, Side, TaskGraph, View, TITLE_CHARS};
use crate::new_task::{self, Ask, Link, NewTask, Stage};
use crate::progress;
use crate::refs::{self, Links, Texts};
use crate::route;
use crate::seed::{self, SeedProject};
use crate::seen::Seen;
use crate::settings::{self, ProjectSettings};
use crate::tags::{self, Tags};
use crate::theme::{self, colors};
use crate::tree;
use eframe::egui::{self, Color32, RichText};
use egui_graphs::{
    set_layout_state, DrawContext, GraphChange, GraphView, GraphViewResponse,
    LayoutHierarchicalOrientation, LayoutLayered, LayoutStateLayered, MetadataFrame,
    SettingsInteraction, SettingsNavigation, SettingsStyle,
};
use model::Values;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// What the page tells the app.
pub enum Msg {
    Graph(Input),
    Highlight(HashSet<u64>),
    /// The log of the session of that id.
    Log(u64, Vec<model::LogEntry>),
    /// What the server answered to a play: a line `session <id>` for each session that has the
    /// tasks now, then what was done in words.
    Played(String),
    /// A click on the notification of that session.
    Open(u64),
    /// Why the server did not start the saved plan of that session.
    Refused(u64, String),
    /// Why the server did not do what the owner wanted of that grooming; empty when it did.
    GroomRefused(u64, String),
    /// What the server said to a new task: the lines `task <id>` and `session <id>`, or why there is none.
    Created(Result<String, String>),
    /// What is in a file that was dropped on the window of a new task: the number of the task and the name.
    Dropped(u64, String, Result<Vec<u8>, String>),
    /// The unfinished tasks the server keeps, as JSON, or why there are none.
    Drafts(Result<String, String>),
    /// The images of one of them by its key, or why they do not come.
    DraftImages(u64, Result<Vec<u8>, String>),
    /// What a model proposes for the task that is typed, by its number: JSON, or why there is nothing.
    Proposed(u64, Result<String, String>),
    /// What the server said to a request about the settings of a project, by its number: JSON, or why not.
    Configured(u64, Result<String, String>),
    /// What the server said to a request of the window that seeds a project, by its number.
    Seeded(u64, Result<String, String>),
    /// What another page showed: this one shows it with the next graph.
    Seen(Seen),
    /// The stored layout, as lines (`layout`): the page gets it once, before the first graph.
    Layout(String),
}

thread_local! {
    static INBOX: RefCell<Vec<Msg>> = const { RefCell::new(Vec::new()) };
    /// The picked tasks (the selection) when they changed; the page sends them to the server.
    static PICK: RefCell<Option<Vec<u64>>> = const { RefCell::new(None) };
    /// The tasks of a click on the play button, who gets them (`new`: a new session) and the model; the page
    /// sends them to the server.
    static GROOM: RefCell<Option<Vec<u64>>> = const { RefCell::new(None) };
    /// The requests about groomings, the path and the body; the page sends each to the server, in order.
    static GROOMING: RefCell<Vec<(String, String)>> = const { RefCell::new(Vec::new()) };
    static PLAY: RefCell<Option<(Vec<u64>, String, bool)>> = const { RefCell::new(None) };
    /// The task typed in the window, as the body of a request; the page sends it to the server.
    static NEW: RefCell<Option<Vec<u8>>> = const { RefCell::new(None) };
    /// What the server is to be asked about the unfinished tasks, in order.
    static DRAFTS: RefCell<Vec<Ask>> = const { RefCell::new(Vec::new()) };
    /// What the owner sees, as of the last frame (`App::seen`).
    static SEEN: RefCell<Option<Seen>> = const { RefCell::new(None) };
    static STOP: Cell<Option<&'static str>> = const { Cell::new(None) };
    /// What still works while the owner is asked whether the server stops all the same.
    static WORK: RefCell<String> = const { RefCell::new(String::new()) };
    /// What a model is asked about the task that is typed: its number and the body of a request.
    static PROPOSE: RefCell<Option<(u64, String)>> = const { RefCell::new(None) };
    /// What the server is asked about the settings of a project.
    static CONFIG: RefCell<Option<settings::Request>> = const { RefCell::new(None) };
    /// What the server is asked by the window that seeds a project, in order.
    static SEED: RefCell<Vec<seed::Request>> = const { RefCell::new(Vec::new()) };
    /// The image whose link the pointer is on, its url and the pointer: the page shows it there.
    static PREVIEW: RefCell<Option<(String, f32, f32)>> = const { RefCell::new(None) };
    /// The id of the session of a click on its `end` button; the page sends it to the server.
    static END: Cell<Option<u64>> = const { Cell::new(None) };
    static UPDATE: Cell<Option<&'static str>> = const { Cell::new(None) };
    static ACCOUNT: Cell<Option<&'static str>> = const { Cell::new(None) };
    static TYPING: Cell<bool> = const { Cell::new(false) };
    /// What the browser says of notifications (`Notify`), and the click that turns them on.
    static NOTIFY: Cell<Notify> = const { Cell::new(Notify::Fine) };
    static ALLOW: Cell<bool> = const { Cell::new(false) };
    /// What the owner did to a plan: the session, the action (`answer`, `decline`, `restore`,
    /// `edit`; `start`, `keep` and `terminal` to a hook that waits) and its body; the page sends each to the server.
    static PLAN: RefCell<Vec<(u64, &'static str, String)>> = const { RefCell::new(Vec::new()) };
    /// The session whose log the page shows, and how many entries it has.
    static LOG: Cell<Option<(u64, usize)>> = const { Cell::new(None) };
    /// The changes of the layout that the page has not sent to the server yet.
    static LAYOUT: RefCell<Outbox> = RefCell::new(Outbox::default());
}

/// The changes of the layout as lines for the server, once the layout rests (or at once with
/// `force`, when the page closes); None when there is none or the layout still changes.
pub fn take_layout(force: bool) -> Option<String> {
    LAYOUT.with(|l| l.borrow_mut().take(now_ms(), force))
}

/// Unix milliseconds now, by the clock of the browser.
fn now_ms() -> f64 {
    #[cfg(target_arch = "wasm32")]
    {
        js_sys::Date::now()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0.0, |d| d.as_secs_f64() * 1000.0)
    }
}

/// The session the owner ended with its `end` button, if any since the last call.
pub fn take_end() -> Option<u64> {
    END.with(|e| e.take())
}

/// What the owner clicked beside the version, if anything since the last call: `check`, `update` or
/// `restart`.
pub fn take_update() -> Option<&'static str> {
    UPDATE.with(Cell::take)
}

/// What the owner sees, as JSON; empty before the first frame.
pub fn seen() -> String {
    SEEN.with(|s| serde_json::to_string(&*s.borrow()).unwrap_or_default())
}

/// The click on `stop the server`: `stop`, or `stop yes` when the owner said so after the question.
pub fn take_stop() -> Option<&'static str> {
    STOP.with(Cell::take)
}

/// What still works, as the server says it when it was asked to stop: the page asks the owner.
pub fn set_work(work: &str) {
    WORK.with(|w| *w.borrow_mut() = work.trim().to_string());
}

/// What the owner clicked in the row of the account, if anything since the last call: `login`, `cancel` or `logout`.
pub fn take_account() -> Option<&'static str> {
    ACCOUNT.with(Cell::take)
}

/// Whether the browser lets the page notify the owner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Notify {
    /// It does, or it has no notifications: there is nothing to say.
    Fine,
    /// The owner was not asked yet.
    Ask,
    Blocked,
}

/// What the browser says of notifications: `default`, `granted` or `denied`.
pub fn set_notify(state: &str) {
    NOTIFY.with(|n| {
        n.set(match state {
            "default" => Notify::Ask,
            "denied" => Notify::Blocked,
            _ => Notify::Fine,
        })
    });
}

/// Whether the owner clicked to turn the notifications on since the last call.
pub fn take_notify() -> bool {
    ALLOW.with(Cell::take)
}

/// Whether a text field has the focus: the page does not load itself again then.
pub fn typing() -> bool {
    TYPING.with(Cell::get)
}

/// The tasks the owner is about to have planned, if the list of a play button was opened since the last
/// call: the server lets a small model look at them.
pub fn take_groom() -> Option<Vec<u64>> {
    GROOM.with(|g| g.borrow_mut().take())
}

/// What the owner did to the groomings since the last call, in order: the path and the body of a request.
pub fn take_grooming() -> Vec<(String, String)> {
    GROOMING.with(|g| std::mem::take(&mut *g.borrow_mut()))
}

/// The tasks the owner sent with the play button and the model of the agent, if any since the
/// last call.
pub fn take_play() -> Option<(Vec<u64>, String, bool)> {
    PLAY.with(|p| p.borrow_mut().take())
}

/// The task the owner created in the window, if any since the last call: the body of `POST /new`.
pub fn take_new() -> Option<Vec<u8>> {
    NEW.with(|n| n.borrow_mut().take())
}

/// The next thing to ask the server about the unfinished tasks, if there is one.
pub fn take_draft() -> Option<Ask> {
    DRAFTS.with(|d| {
        let mut d = d.borrow_mut();
        (!d.is_empty()).then(|| d.remove(0))
    })
}

/// The number of the task that is typed and the body of `POST /propose`, if a model is to be asked since the last
/// call.
pub fn take_propose() -> Option<(u64, String)> {
    PROPOSE.with(|p| p.borrow_mut().take())
}

/// The request about the settings of a project since the last call: its number, the project and its body.
pub fn take_config() -> Option<settings::Request> {
    CONFIG.with(|c| c.borrow_mut().take())
}

/// The next request of the window that seeds a project: its number, its url and its body.
pub fn take_seed() -> Option<seed::Request> {
    SEED.with(|s| {
        let mut all = s.borrow_mut();
        (!all.is_empty()).then(|| all.remove(0))
    })
}

/// The image the page shows beside the pointer now: its url, and the pointer in points of the browser.
pub fn wants_preview() -> Option<(String, f32, f32)> {
    PREVIEW.with(|p| p.borrow().clone())
}

/// What the owner did to the plans since the last call, in order.
pub fn take_plan() -> Vec<(u64, &'static str, String)> {
    PLAN.with(|p| std::mem::take(&mut *p.borrow_mut()))
}

/// The session whose log the page shows now, with the number of its entries.
pub fn wants_log() -> Option<(u64, usize)> {
    LOG.with(Cell::get)
}

/// The picked tasks if they changed since the last call.
pub fn take_pick() -> Option<Vec<u64>> {
    PICK.with(|p| p.borrow_mut().take())
}

/// Unix seconds now, by the clock of the browser; 0 outside of it.
fn now_secs() -> u64 {
    #[cfg(target_arch = "wasm32")]
    {
        (js_sys::Date::now() / 1000.0) as u64
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs())
    }
}

/// `14:05 UTC`, and `10-18 14:05 UTC` when `now` is on another day: a unix time (`model::utc`).
pub fn clock(secs: u64, now: u64) -> String {
    let (at, today) = (model::utc(secs), model::utc(now));
    let day = "2026-10-18".len();
    let from = if at[..day] == today[..day] {
        day + 1
    } else {
        "2026-".len()
    };
    at[from..].to_string()
}

/// `5s`, `3m`, `2h`, `4d`: how long ago, in the biggest whole unit; days from two on.
pub fn ago(secs: u64) -> String {
    match secs {
        0..=59 => format!("{secs}s"),
        60..=3599 => format!("{}m", secs / 60),
        3600..=172_799 => format!("{}h", secs / 3600),
        _ => format!("{}d", secs / 86400),
    }
}

/// Queues a message for the app; it is taken on the next frame.
pub fn send(m: Msg) {
    INBOX.with(|i| i.borrow_mut().push(m));
}

/// A graph of one card or a few close ones would be zoomed until a card fills the page; the fit
/// never zooms in beyond the real size of a card.
const MAX_FIT_ZOOM: f32 = 1.0;
/// The room between the trees of two projects, card edge to card edge: the areas behind them
/// (`areas::AREA_PAD` on each side) stay apart.
const PROJECT_GAP: f32 = 2.0 * areas::AREA_PAD + 20.0;
/// the zoom per point of the mouse wheel, without a modifier key (the factor is `exp(delta * speed)`)
const WHEEL_ZOOM_SPEED: f32 = 0.002;

/// The knobs of the view, for a quick setup by hand; the defaults are what the page looked like
/// before they existed.
#[derive(Clone, Debug, PartialEq)]
struct Settings {
    /// The gap between two levels, card edge to card edge.
    level_gap: f32,
    /// The gap between two cards of a level.
    row_gap: f32,
    card_w: f32,
    card_h: f32,
    title_chars: usize,
    wires: bool,
    /// An area behind the trees of each project.
    project_areas: bool,
    corner: f32,
    stroke: f32,
    head: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            level_gap: 110.0,
            row_gap: 40.0,
            card_w: card::W,
            card_h: card::H,
            title_chars: TITLE_CHARS,
            wires: true,
            project_areas: true,
            corner: 10.0,
            stroke: 1.0,
            head: 7.0,
        }
    }
}

impl Settings {
    /// Whether a change from `old` moves the cards, so the layout is made again.
    fn relayouts(&self, old: &Settings) -> bool {
        (
            self.level_gap,
            self.row_gap,
            self.card_w,
            self.card_h,
            self.title_chars,
        ) != (
            old.level_gap,
            old.row_gap,
            old.card_w,
            old.card_h,
            old.title_chars,
        )
    }
}

/// A running replay of the project evolution: the tasks of the set it started on, by id.
struct Replay {
    order: Vec<u64>,
    /// How many of `order` are revealed.
    shown: usize,
    /// The time of the page at which the next task is revealed.
    next_at: f64,
    /// The filters the replay started on.
    set: Cut,
}

/// What a fit of the `fit` box was made for: the places of the cards (id, x, y) and the fitted
/// tasks (None: every card).
type FitKey = (Vec<(u64, i32, i32)>, Option<Vec<u64>>);

/// A box of a search: the values chosen in it and the text that is typed. The values of a group
/// (the tags, the projects) are names of a list; the ones of a text box are any text.
#[derive(Default)]
struct Pick {
    /// The chosen values.
    sel: BTreeSet<String>,
    /// The switch of the box: every value must match (AND), not any of them (OR).
    all: bool,
    query: String,
}

impl Pick {
    /// The chosen names of a group; what is typed is no value before it is chosen.
    fn names(&self) -> Values {
        Values::new(self.sel.clone(), self.all)
    }

    /// The texts of a search: the chosen ones and the one that is being typed. A lone `:` is the
    /// start of `:p` or `:t`, and no text yet.
    fn texts(&self) -> Values {
        let typed = Some(self.query.as_str()).filter(|q| *q != ":");
        Values::texts(self.sel.iter().map(String::as_str).chain(typed), self.all)
    }

    /// The typed text becomes a value.
    fn take_text(&mut self) {
        let text = std::mem::take(&mut self.query).trim().to_lowercase();
        if !text.is_empty() {
            self.sel.insert(text);
        }
    }
}

/// The filters the owner picked and that opened no level yet: the search, the chips and the interval of
/// time. They are a preview on the tasks of the open level. The tabs `tasks` and `areas` share them.
#[derive(Default)]
struct Filters {
    /// The texts of the search.
    text: Pick,
    /// The tags of the search.
    tags: Pick,
    /// The projects of the search.
    projects: Pick,
    /// The chips of the states.
    chips: model::Chips,
    /// The two sliders of the row `time`.
    span: model::Span,
    /// The chips under them; while one is on they set the interval.
    presets: model::Presets,
}

impl Filters {
    /// The filters as one value. The same search typed another way (spaces around it, another case)
    /// is no change.
    fn cut(&self) -> Cut {
        let cut = Cut {
            texts: self.text.texts(),
            tags: self.tags.names(),
            projects: self.projects.names(),
            chips: self.chips,
            presets: self.presets,
            span: self.span,
        };
        cut.at(now_secs())
    }

    /// Nothing is picked any more.
    fn clear(&mut self) {
        *self = Filters::default();
    }

    /// The values of a level are picks again, beside the ones that are there.
    fn put(&mut self, cut: Cut) {
        let values = [
            (&mut self.text, &cut.texts),
            (&mut self.tags, &cut.tags),
            (&mut self.projects, &cut.projects),
        ];
        for (pick, of) in values {
            pick.sel.extend(of.of().iter().cloned());
            pick.all |= of.all();
        }
        self.chips = self.chips.plus(cut.chips);
        if cut.uses(Facet::Time) {
            (self.presets, self.span) = (cut.presets, cut.span);
        }
    }
}

/// How long a slider of the time rests before it opens a level, in seconds.
const FILTER_REST: f64 = 0.3;

/// The height of a row of the list of the levels.
const LAYERS_ROW: f32 = 28.0;

/// The least widths of the bars: one that is dragged under it hides. The row of the buttons of a grooming fits
/// the details.
const SESSIONS_MIN: f32 = 200.0;
const DETAILS_MIN: f32 = 360.0;

/// How much of a title the chip of a level has.
const LAYER_CHARS: usize = 24;

/// `text`, cut to `chars` characters.
fn short(text: &str, chars: usize) -> String {
    if text.chars().count() <= chars {
        return text.to_string();
    }
    let cut: String = text.chars().take(chars - 1).collect();
    format!("{}…", cut.trim_end())
}

/// How long the page says why no level opened, in seconds.
const NOTICE_SECS: f64 = 3.0;

/// How close to a bridge the pointer is on it, in points.
const BRIDGE_REACH: f32 = 6.0;

/// The way of the view between the levels, and the rest of a slider before it opens one.
#[derive(Default)]
struct Way {
    /// Where the sliders were when they were last looked at.
    asked: model::Span,
    /// When the change of them has rested.
    due: Option<f64>,
    /// The view at the base before the first level moved it, while the owner has not moved it by hand.
    before: Option<Frame>,
    /// The flight goes back to that view.
    homing: bool,
    /// An update changed the tasks of the open level, or closed it.
    changed: bool,
}

impl Way {
    /// The view is where the owner wants it: there is none to go back to.
    fn stay(&mut self) {
        (self.before, self.homing) = (None, false);
    }
}

/// What the search over a bar finds: `/` opens it for the tasks, ctrl+/ for the sessions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Of {
    Tasks,
    Sessions,
}

/// What the search goes by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum By {
    Text,
    Projects,
    Tags,
}

impl By {
    /// The mode a typed text switches to, and what is left of the text.
    fn typed(text: &str) -> Option<(By, &str)> {
        let projects = text.strip_prefix(":p").map(|rest| (By::Projects, rest));
        projects.or_else(|| text.strip_prefix(":t").map(|rest| (By::Tags, rest)))
    }

    /// The word on the chip of the mode.
    fn name(self) -> &'static str {
        match self {
            By::Text => "text",
            By::Projects => "project",
            By::Tags => "tag",
        }
    }

    /// What a value means, for its hover: a tag has a description.
    fn mean(self, tags: &[model::Tag], value: &str) -> String {
        match self {
            By::Tags => model::tag_hint(tags, value),
            _ => String::new(),
        }
    }

    /// The colour of a value.
    fn color(self, value: &str) -> Color32 {
        match self {
            By::Text => colors().grey,
            By::Projects => theme::project(value),
            By::Tags => theme::tag(value),
        }
    }
}

/// The open search: an input over the top of a bar. What is typed is the `query` of its `Pick`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Overlay {
    of: Of,
    by: By,
    /// The name under the input that the arrow keys chose.
    at: Option<usize>,
    /// Opened in this frame: the click that did it is no click beside it.
    fresh: bool,
}

pub struct App {
    /// The left bar (the sessions) and the right bar (the details) are shown.
    left_open: bool,
    right_open: bool,
    /// Fit the view to the cards whenever one of them moves (the checkbox `fit`, off by default);
    /// space fits once.
    fit: bool,
    /// The card places and the fitted tasks (`fit_ids`) the view was last fitted for.
    fitted_for: FitKey,
    /// The card in the hand: its id and where it sits against the pointer (canvas coordinates).
    grab: Option<(u64, egui::Vec2)>,
    /// Where the picture started, across, when that card was taken.
    grab_top: Option<f32>,
    replay: Option<Replay>,
    /// The open tab: the layout of the cards.
    view: View,
    areas: areas::Params,
    /// Draw the areas with edges that fade out, so that they fuse into each other.
    gradient: bool,
    /// The filters that opened no level yet.
    filters: Filters,
    /// The levels a focus, a search and the filters opened.
    levels: Levels,
    /// What the tasks of the levels were counted for: the update of the tasks and
    /// focus and the day.
    levels_for: (u64, u64),
    /// The chips of the list of the layers that are selected: their row (`Levels::go`), the one that was clicked
    /// first and the one at the other end.
    layer_pick: Option<(Option<u64>, usize, usize)>,
    /// The name that is typed for them, while its input is open.
    naming: Option<String>,
    /// The last days the page opens with, a look of the base and no level: the older tasks fade while
    /// nothing is picked there. None once the owner switched it off.
    look: Option<model::Span>,
    /// The times of the first and the last task the page has got: the axis of the time filter. It
    /// only widens, for the server leaves the closed tasks out when none of them can pass.
    axis: Option<(u64, u64)>,
    /// The search that is open over a bar.
    overlay: Option<Overlay>,
    /// The texts of the search of the sessions: only the ones that match are listed. Not
    /// a filter of the page, so it does not touch the selection or the focus.
    session_text: Pick,
    /// The projects of that search: only the sessions of the chosen ones are listed (of every
    /// project when none is chosen).
    session_projects: Pick,
    /// The tags of that search: a session has the tags of its tasks.
    session_tags: Pick,
    /// The log of the session that is shown: its id and the entries.
    log: Option<(u64, Vec<model::LogEntry>)>,
    /// The task whose link (a task of a session, of the details, of a multiselect) the pointer is
    /// on in this frame: its card looks selected, with its cones lit, while it lasts. A look
    /// only: the selection, the details and the picks the server gets do not change.
    links: Links,
    /// The task of a hovered link of a session card: the right bar previews it (`shown_details`).
    /// The links of the right bar itself do not: the preview would take them from under the
    /// pointer.
    link_preview: Cell<Option<u64>>,
    /// The task whose card is under the pointer in the explorer, as of the last frame: it looks
    /// like a hovered link (`marked`) and the right bar previews it.
    card_hover: Option<u64>,
    /// The task whose context menu is open.
    menu: Option<u64>,
    /// The session whose card the pointer is on in this frame: its tasks look selected, with their
    /// cones lit, and the right bar previews its summary. A look only, as `Links`.
    session_hover: Cell<Option<u64>>,
    /// The session whose card was clicked: its tasks are the focus, and the right bar has its
    /// summary, until the selection changes.
    session_focus: Option<u64>,
    /// The Claude Code session of that session, by which it is found when its id changes.
    session_claude: String,
    /// The owner left the level of that session: its tasks are only selected.
    session_landed: bool,
    /// A click on empty space inside the open layer took the focus off: the layer stays, and nothing marks what
    /// opened it. Until another level opens or one is left.
    unmarked: bool,
    /// The owner has moved the view by hand since the last flight: it does not follow the focus.
    held: bool,
    /// The filters the picks were last checked against (`drop_picks`).
    filtered_by: Cut,
    /// Counts the switches of the view: the collapsed settings start closed again.
    epoch: u32,
    /// The force layout of the areas view; None until the view needs it.
    sim: Option<areas::Sim>,
    settings: Settings,
    input: Input,
    /// Counts the updates of `input`.
    updates: u64,
    tag_view: TagView,
    cli_highlight: HashSet<u64>,
    selected: Option<u64>,
    /// The tasks of a multiselect (ctrl, cmd or shift click); empty while one task is selected.
    multi: BTreeSet<u64>,
    /// Where the cards of the open level were in the last frame: when one moves, the view follows.
    focus_at: BTreeMap<u64, egui::Pos2>,
    /// The tasks these cards were of.
    focus_of: BTreeSet<u64>,
    /// The flight of the view to the focused tasks, while it runs.
    flight: Option<Flight>,
    way: Way,
    /// The view of the page in this frame.
    eye: Option<Frame>,
    /// What the page says over the graph, and until when.
    notice: Option<(&'static str, f64)>,
    /// The picks last handed to the page, to send only a change.
    published: BTreeSet<u64>,
    /// The window that creates a task.
    new_task: NewTask,
    project_settings: ProjectSettings,
    seed_project: SeedProject,
    /// What another page showed, until the graph is there.
    to_show: Option<Seen>,
    /// The task it created last, until the graph has it and the view focuses it.
    new_id: Option<u64>,
    /// The id of the session the last play made, until the graph has it and the view focuses it.
    play_session: Option<u64>,
    /// The session of the notification that was clicked; it is focused in the next frame.
    open_session: Option<u64>,
    /// Why the last play did nothing, and the tasks that were picked then; empty when it did.
    play_refused: (BTreeSet<u64>, String),
    /// Why the last start of a saved plan did nothing, with its session.
    start_refused: Option<(u64, String)>,
    /// Why the server did not do the last thing the owner wanted of a grooming.
    groom_refused: Option<(u64, String)>,
    /// What the owner types for a task in its details, by its id, until it is sent or cancelled.
    forms: BTreeMap<u64, Form>,
    /// The task whose form was asked for in this frame.
    form_asked: Cell<Option<u64>>,
    /// The resume line copied last and the time of the page it was copied at: its row says so.
    copied: std::cell::RefCell<Option<(String, f64)>>,
    /// The ids of the tasks the graph was built for.
    built_for: Vec<u64>,
    graph: TaskGraph,
    /// The layout of both tabs as the owner left it: where a card is put, and what is kept.
    layout: Layout,
    /// The graph was built again: the state of the layered layout is set before it is shown.
    relayout: bool,
    /// The cards of that graph have no kept place: the layout of the tab places them.
    auto: bool,
    /// The zoom and the pan of the open tab are put back from the kept layout: after the stored
    /// layout came, and after a change of tab.
    restore_frame: bool,
    /// The corner of the canvas on the page in the previous frame: a bar that opens or closes
    /// moves it.
    origin: Option<egui::Pos2>,
    /// The frames left in which the view is fitted to the cards: one for space, a few for the
    /// first picture of a tab and for `r`, which lay the cards out first.
    fit_once: u8,
    /// The fits of `fit_once` take every card (the first picture of a tab, `r`, the settling of
    /// `areas`); space clears it, so that its fit takes the picks and their lit cones.
    fit_all: bool,
    /// The first picture of the areas tab moves for a while: the fit follows the cards until they
    /// rest, or until a card is taken in the hand.
    fit_settling: bool,
    markdown: Texts,
    /// The wires and the card positions they were routed for; None when they must be routed
    /// again whatever the positions are (an empty list is the positions of a graph with no card).
    wires: Vec<route::Wire>,
    wires_for: Option<Vec<(u64, i32, i32)>>,
    /// The layers of the open levels above the graph, the lowest first.
    lifts: Vec<Lift>,
    /// The way of the cards to the layer, inside it, or back to the ground, while they move.
    motion: Option<Motion>,
    /// The cards that were in the layer when the motion began: a task that is not drawn on the ground
    /// has no other one on its way down.
    ghosts: HashMap<u64, card::Card>,
    /// The library lays the first picture of the ground out in this frame.
    unlaid: bool,
}

/// What the tab `tags` draws.
#[derive(Default)]
struct TagView {
    tags: Tags,
    /// Its cards, by the ids of `tags`.
    graph: TaskGraph,
    /// The areas of the projects behind them.
    areas: Vec<(String, egui::Rect)>,
    /// What it was built for: the update of the data, the filters, the change of the levels and the geometry
    /// of the cards.
    built_for: Option<(u64, Cut, u64, Settings)>,
    /// The tag that was clicked, and the one under the pointer as of the last frame, each by its
    /// project and its name: the ids change with the filters.
    selected: Option<(String, String)>,
    hover: Option<(String, String)>,
}

/// The layer a level lifts above the graph (`lift`).
struct Lift {
    /// What it was made for.
    key: LiftKey,
    /// The place of every lifted card.
    at: HashMap<u64, egui::Pos2>,
    /// Its cards, as `App::graph` has the ones of the ground.
    graph: TaskGraph,
    wires: Vec<route::Wire>,
}

/// What the layer depends on.
#[derive(Clone, PartialEq)]
struct LiftKey {
    updates: u64,
    /// The tasks the level is about (`levels::Level::up`).
    up: BTreeSet<u64>,
    /// Every task of it that is drawn.
    members: HashSet<u64>,
    settings: Settings,
}

/// The cards of a layer, for the ones on their way down.
fn cards_of(l: &Lift) -> HashMap<u64, card::Card> {
    let nodes = l.graph.nodes_iter();
    nodes
        .map(|(_, n)| (n.payload().0, card::Card::from(n.props().clone())))
        .collect()
}

/// No card of `graph` is under the pointer any more: another layer is over it.
fn unhover(graph: &mut TaskGraph) {
    if let Some(i) = graph.hovered_node() {
        if let Some(n) = graph.node_mut(i) {
            n.set_hovered(false);
        }
        graph.set_hovered_node(None);
    }
}

/// The rectangle around the cards that stand at `at`, with some room.
fn around(at: &HashMap<u64, egui::Pos2>) -> egui::Rect {
    let size = egui::Vec2::from(card::size());
    let card = |p: &egui::Pos2| egui::Rect::from_center_size(*p, size);
    let all = at.values().map(card);
    all.fold(egui::Rect::NOTHING, |a, b| a.union(b))
        .expand(28.0)
}

/// The drawn cards, each once, are the tasks of `want`, whatever their order.
fn same_set(drawn: &[u64], want: &HashSet<u64>) -> bool {
    drawn.len() == want.len() && drawn.iter().all(|id| want.contains(id))
}

/// The ends of the links that are in one list and not in the other.
fn edge_ends(old: &[(u64, u64, bool)], new: &[(u64, u64, bool)]) -> Vec<u64> {
    let mut ends: Vec<u64> = old
        .iter()
        .filter(|e| !new.contains(e))
        .chain(new.iter().filter(|e| !old.contains(e)))
        .flat_map(|(a, b, _)| [*a, *b])
        .collect();
    ends.sort_unstable();
    ends.dedup();
    ends
}

/// The tasks and the links of a graph, a link with whether it is a `caused by`.
fn shape(i: &Input) -> (Vec<u64>, Vec<(u64, u64, bool)>) {
    let edges = i.edges.iter().map(|(a, b)| (*a, *b, false));
    let causes = i.causes.iter().map(|(a, b)| (*a, *b, true));
    let links = edges.chain(causes).collect();
    (i.nodes.iter().map(|t| t.id).collect(), links)
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::register(&cc.egui_ctx);
        let mut app = Self::blank();
        app.open_filters(now_secs());
        app
    }

    /// The look the page opens with, at the time `now`.
    fn open_filters(&mut self, now: u64) {
        self.look = Some(model::Presets::opening().span(now));
    }

    /// The app before the first graph; it needs no egui context.
    fn blank() -> Self {
        let input = Input::default();
        Self {
            left_open: true,
            right_open: true,
            replay: None,
            fit: false,
            fitted_for: (Vec::new(), None),
            grab: None,
            grab_top: None,
            view: View::Tasks,
            areas: areas::Params::default(),
            gradient: true,
            filters: Filters::default(),
            levels: Levels::default(),
            levels_for: (0, 0),
            layer_pick: None,
            naming: None,
            look: None,
            axis: None,
            session_text: Pick::default(),
            session_projects: Pick::default(),
            session_tags: Pick::default(),
            overlay: None,
            log: None,
            links: Links::default(),
            link_preview: Cell::new(None),
            card_hover: None,
            menu: None,
            session_hover: Cell::new(None),
            session_focus: None,
            session_claude: String::new(),
            session_landed: false,
            unmarked: false,
            held: false,
            epoch: 0,
            sim: None,
            settings: Settings::default(),
            graph: model::build(&input, TITLE_CHARS),
            input,
            updates: 0,
            tag_view: TagView::default(),
            cli_highlight: HashSet::new(),
            filtered_by: Cut::default(),
            selected: None,
            multi: BTreeSet::new(),
            focus_at: BTreeMap::new(),
            focus_of: BTreeSet::new(),
            flight: None,
            way: Way::default(),
            eye: None,
            notice: None,
            published: BTreeSet::new(),
            new_task: NewTask::default(),
            project_settings: ProjectSettings::default(),
            seed_project: SeedProject::default(),
            to_show: None,
            new_id: None,
            play_session: None,
            open_session: None,
            play_refused: (BTreeSet::new(), String::new()),
            start_refused: None,
            groom_refused: None,
            forms: BTreeMap::new(),
            form_asked: Cell::new(None),
            copied: std::cell::RefCell::new(None),
            built_for: Vec::new(),
            layout: Layout::default(),
            relayout: true,
            auto: true,
            restore_frame: false,
            origin: None,
            fit_once: 0,
            fit_all: false,
            fit_settling: false,
            markdown: Texts::default(),
            wires: Vec::new(),
            wires_for: None,
            lifts: Vec::new(),
            motion: None,
            ghosts: HashMap::new(),
            unlaid: false,
        }
    }

    fn take_messages(&mut self) {
        let msgs: Vec<Msg> = INBOX.with(|i| std::mem::take(&mut *i.borrow_mut()));
        for m in msgs {
            match m {
                Msg::Graph(input) => {
                    self.apply(input);
                    if let Some(seen) = self.to_show.take() {
                        self.show_seen(seen);
                    }
                }
                Msg::Highlight(h) => self.cli_highlight = h,
                Msg::Log(session, entries) => self.log = Some((session, entries)),
                Msg::Played(said) => self.played(&said),
                Msg::Open(id) => self.open_session = Some(id),
                Msg::Refused(session, why) => self.start_refused = Some((session, why)),
                Msg::GroomRefused(id, why) => match self.forms.get_mut(&id).filter(|f| f.sent) {
                    // the answer to a form: it is over, or stays with what was typed
                    Some(_) if why.is_empty() => {
                        self.forms.remove(&id);
                    }
                    Some(form) => (form.sent, form.why) = (false, why),
                    None => self.groom_refused = Some((id, why)).filter(|r| !r.1.is_empty()),
                },
                Msg::Created(said) => self.created(said),
                Msg::Dropped(n, name, bytes) => {
                    self.new_task.dropped(n, name, bytes, now_ms() as u64)
                }
                Msg::Drafts(said) => self.new_task.keeps(said),
                Msg::DraftImages(key, bytes) => self.new_task.fetched(key, bytes, now_ms() as u64),
                Msg::Proposed(n, said) => self.new_task.proposes(n, said),
                Msg::Configured(n, said) => self.project_settings.answered(n, said),
                // the graph has the new project a moment later: the view goes to its first task then
                Msg::Seeded(n, said) => {
                    self.new_id = self.seed_project.answered(n, said).or(self.new_id)
                }
                Msg::Seen(seen) => self.to_show = Some(seen),
                Msg::Layout(text) => {
                    self.layout = Layout::parse(&text);
                    self.levels
                        .load(self.layout.bases.values().cloned().collect());
                    // they are counted with the next look at the levels
                    self.levels_for = (0, 0);
                    self.restore_frame = true;
                    if !self.input.nodes.is_empty() {
                        self.rebuild();
                    }
                }
            }
        }
    }

    /// A play was answered: its session is focused as soon as the graph has it. With no session the
    /// answer says why, under the button.
    fn played(&mut self, said: &str) {
        let session = said.lines().find_map(|l| l.strip_prefix("session "));
        self.play_session = session.and_then(|g| g.parse().ok());
        let why = match self.play_session {
            Some(_) => String::new(),
            None => said.trim().to_string(),
        };
        self.play_refused = (self.picks(), why);
    }

    /// The server answered the window: the view goes to the task, or to the session that grooms it, as soon
    /// as the graph has it. A task that is not groomed says why under its buttons.
    fn created(&mut self, said: Result<String, String>) {
        let said = match said {
            Ok(said) => said,
            Err(why) => return self.new_task.refused(&why),
        };
        self.new_task.created();
        let id = |name: &str| {
            said.lines()
                .find_map(|l| l.strip_prefix(name)?.parse().ok())
        };
        self.new_id = id("task ");
        self.play_session = id("session ");
        let why = said.lines().nth(1).filter(|_| self.play_session.is_none());
        self.play_refused = (
            self.new_id.into_iter().collect(),
            why.unwrap_or_default().to_string(),
        );
    }

    /// The project a new task is for: the one whose area takes the most of the canvas `area`, else the one of
    /// the selected task, else the one with the most tasks.
    fn main_project(&self, ui: &egui::Ui, area: egui::Rect) -> String {
        let roots = &self.input.roots;
        let areas = match self.view {
            View::Tasks => self.project_areas(),
            View::Areas => self.project_halos(),
            View::Tags => Vec::new(),
        };
        let held = |(project, bounds): (String, egui::Rect)| {
            let root = new_task::holder(&project, roots)?.clone();
            Some((root, area_on_page(ui, area, bounds)))
        };
        let areas: Vec<_> = areas.into_iter().filter_map(held).collect();
        let known = |r: &&String| roots.contains(r);
        let of = |t: &&model::Task| Some(t.id) == self.selected;
        let selected = || self.input.nodes.iter().find(of).map(|t| &t.root);
        let most = || {
            let count = count(self.input.nodes.iter().map(|t| &t.root).filter(known));
            let most = count
                .iter()
                .max_by_key(|(name, n)| (**n, std::cmp::Reverse(**name)));
            most.map(|(name, _)| name.to_string())
        };
        new_task::largest(&areas, area)
            .or_else(|| selected().filter(known).cloned())
            .or_else(most)
            .or_else(|| roots.first().cloned())
            .unwrap_or_default()
    }

    /// Opens the window that was asked for, the one of a new task or of the settings, now that the canvas `area` is known.
    fn open_new_task(&mut self, ui: &egui::Ui, area: egui::Rect) {
        if self.new_task.stage == Stage::Asked {
            let root = self.main_project(ui, area);
            self.new_task.open(root);
            ui.ctx().request_repaint();
        }
        if self.project_settings.stage == settings::Stage::Asked {
            let root = self.main_project(ui, area);
            self.project_settings.open(root, &self.input.roots);
            ui.ctx().request_repaint();
        }
    }

    /// ctrl+n asks for the window that creates a task, when no text field but the one of a search has the
    /// keyboard; the open window is drawn, before the page gets the keys.
    fn new_task_ui(&mut self, ctx: &egui::Context) {
        let asked = ctx.input(|i| {
            i.events.iter().any(|e| match e {
                egui::Event::Key {
                    key: egui::Key::N,
                    pressed: true,
                    modifiers: m,
                    ..
                } => m.ctrl && !(m.alt || m.shift || m.mac_cmd),
                _ => false,
            })
        });
        let free = !ctx.egui_wants_keyboard_input() || self.overlay.is_some();
        self.project_settings.ui(ctx, &self.input);
        if let Some(asks) = self.project_settings.take() {
            CONFIG.with(|c| *c.borrow_mut() = Some(asks));
        }
        self.seed_project.ui(ctx);
        while let Some(asks) = self.seed_project.take() {
            SEED.with(|s| s.borrow_mut().push(asks));
        }
        let window = self.project_settings.is_open() || self.seed_project.is_open();
        if asked && free && !self.new_task.is_open() && !window {
            self.close_overlay();
            self.new_task.ask();
            ctx.request_repaint();
        }
        if let Some(body) = self.new_task.ui(ctx, &self.input, now_ms() as u64) {
            NEW.with(|n| *n.borrow_mut() = Some(body));
        }
        DRAFTS.with(|d| d.borrow_mut().append(&mut self.new_task.asks));
        let now = ctx.input(|i| i.time);
        if let Some(asks) = self.new_task.propose(ctx, now) {
            PROPOSE.with(|p| *p.borrow_mut() = Some(asks));
            // the line that says so
            ctx.request_repaint();
        }
    }

    /// Focuses the session of the last play once it is there, and the task that was created last.
    fn focus_played(&mut self, now: f64) {
        if let Some(id) = self.new_id {
            if self.input.nodes.iter().any(|t| t.id == id) {
                self.new_id = None;
                self.focus_on(id, now);
            }
        }
        let there = |s: &&model::Session| Some(s.id) == self.play_session;
        if let Some(id) = self.input.sessions.iter().find(there).map(|s| s.id) {
            self.play_session = None;
            self.focus_session(id, now);
        }
        // one that failed has ended; one that is gone since the notification opens nothing
        if let Some(id) = self.open_session.take() {
            if self.session(id).is_some() {
                self.focus_session(id, now);
            }
        }
    }

    /// A new graph or a new state of the sessions is a patch: a card that stays is written again in
    /// place, a new task is put near what it links to, and the cards that stay do not move. The
    /// search, the filters, the view and the settings stay as the owner set them. The graph is
    /// rebuilt when a task or a link goes away or a link joins tasks that are drawn already; its
    /// cards are put where they were (`rebuild`).
    fn apply(&mut self, input: Input) {
        let input = model::with_plans(input);
        // a plan that started was not refused in the end, and neither were tasks that joined one that runs
        let waits = |r: &(u64, String)| {
            let mut all = input.planned.iter().chain(&input.history);
            let runs = |of: &Input| Some(of.sessions.iter().find(|s| s.id == r.0)?.tasks.len());
            all.any(|s| s.id == r.0) || runs(&input).is_some_and(|n| runs(&self.input) == Some(n))
        };
        self.start_refused = self.start_refused.take().filter(waits);
        // the words are about the result that is there
        let ready = |g: &model::Grooming| g.state == model::GroomState::Ready;
        let there = |r: &(u64, String)| {
            let mut all = input.sessions.iter().flat_map(|s| &s.groomings);
            all.any(|g| g.id == r.0 && ready(g))
        };
        self.groom_refused = self.groom_refused.take().filter(there);
        let first = self.input.nodes.is_empty();
        let (old_nodes, old_edges) = shape(&self.input);
        let (new_nodes, new_edges) = shape(&input);
        // tasks may come and go in place; the links between the tasks that stay must be the same
        let kept = |id: &u64| old_nodes.contains(id) && new_nodes.contains(id);
        let only_adds = old_edges
            .iter()
            .filter(|(a, b, _)| kept(a) && kept(b))
            .all(|e| new_edges.contains(e))
            && new_edges
                .iter()
                .filter(|(a, b, _)| kept(a) && kept(b))
                .all(|e| old_edges.contains(e));
        self.input = input;
        self.updates += 1;
        self.axis = match (self.axis, model::axis(&self.input)) {
            (Some(a), Some(b)) => Some((a.0.min(b.0), a.1.max(b.1))),
            (a, b) => a.or(b),
        };
        self.follow_session();
        if self.view == View::Tags {
            // no task is drawn: the graph of the tasks is built again when its tab opens
            return self.rebuild();
        }
        if first || self.replay.is_some() {
            self.rebuild();
            return;
        }
        if !only_adds {
            // a task or a link went: the cards stay where they were, and the trees the changed
            // links touch are drawn again
            let a = edge_ends(&old_edges, &new_edges);
            self.rebuild();
            let shown = self.shown();
            self.redraw(&shown, &a, &[]);
            self.group_projects(None);
            let shown = self.shown();
            model::relabel(&mut self.graph, &shown, self.settings.title_chars);
            return;
        }
        // the drawn set is the same, or the same plus new tasks: the filters decide what is drawn
        if !self.grow() {
            self.rebuild();
            return;
        }
        let shown = self.shown();
        model::relabel(&mut self.graph, &shown, self.settings.title_chars);
    }

    /// The filtered set: the tasks of the open level that the picks let through. At the base with no pick
    /// it is the look of the opening, while it is on.
    fn filtered(&self) -> HashSet<u64> {
        let cut = self.filters.cut();
        let data = self.levels.data();
        match self.look.filter(|_| cut.is_empty() && data.is_none()) {
            Some(span) => {
                let ids = self.input.nodes.iter().map(|t| t.id);
                ids.filter(|id| span.holds(*id)).collect()
            }
            None => cut.pass(&self.input, data),
        }
    }

    /// The tasks drawn: every task, or the ones a replay has revealed. The filters only fade.
    fn shown(&self) -> Input {
        model::only(&self.input, &self.shown_ids())
    }

    /// The ids of the tasks drawn (`shown`), with no copy of the tasks: every frame asks for them.
    fn shown_ids(&self) -> HashSet<u64> {
        let mut keep: HashSet<u64> = self.input.nodes.iter().map(|t| t.id).collect();
        if let Some(r) = &self.replay {
            let revealed: HashSet<u64> = r.order[..r.shown].iter().copied().collect();
            keep.retain(|id| revealed.contains(id));
        }
        keep
    }

    /// What the owner sees, for another page.
    fn seen(&self) -> Seen {
        Seen {
            tab: self.view.name().into(),
            filters: self.filters.cut(),
            look: self.look.is_some(),
            base: self.levels.custom().map(levels::Saved::record),
            levels: self.levels.recipes(),
            hidden: self.levels.hidden().clone(),
        }
    }

    /// Shows what another page showed: its tab, its filters and its levels, with the tasks this page has.
    fn show_seen(&mut self, seen: Seen) {
        if let Some(view) = View::named(&seen.tab) {
            self.set_view(view);
        }
        self.filters.clear();
        self.filters.put(seen.filters);
        self.look = None;
        if seen.look {
            self.open_filters(now_secs());
        }
        self.levels.show(seen.base, seen.levels);
        self.levels.hide(seen.hidden);
        self.wires_for = None;
        // they are counted, and the view flies to the open one
        self.levels.refresh(&self.input, now_secs());
        self.way.changed = self.levels.top().is_some();
    }

    /// Opens the tab of the layout `next`: the cards, the zoom and the pan are as the owner left
    /// them in that tab.
    fn set_view(&mut self, next: View) {
        if self.view == next {
            return;
        }
        self.view = next;
        // the layer of a focus is made again from the ground of this tab
        self.lifts.clear();
        self.motion = None;
        if next == View::Tags {
            // no card of a task is there to be replayed, held or hovered
            self.replay = None;
            self.grab = None;
            self.card_hover = None;
        }
        self.tag_view.hover = None;
        self.wires_for = None;
        self.flight = None;
        // each tab has a view of its own
        self.way.stay();
        self.focus_at.clear();
        // the collapsed settings of the new tab start closed
        self.epoch += 1;
        self.rebuild();
        self.restore_frame = true;
    }

    /// The owner asks for the layout of the open tab to be made again: the kept places go (with
    /// `whole` the zoom and the pan too, so the view is fitted as for a first picture).
    fn reset_layout(&mut self, whole: bool) {
        LAYOUT.with(|out| {
            self.layout
                .reset(self.view, whole, &mut out.borrow_mut(), now_ms())
        });
        self.rebuild();
    }

    /// A change of the drawn set (a replay, new tasks) is made in the graph in
    /// place: the cards that go are taken out, the ones that come are put where they were, or near
    /// what they link to when they were never drawn (`add`), and the others do not move. Returns
    /// false when the set is not the drawn one plus new tasks: the graph is rebuilt then.
    fn grow(&mut self) -> bool {
        let want = self.shown_ids();
        let shown = model::only(&self.input, &want);
        // a task that goes leaves its card out of the graph, the others stay where they are
        let gone: Vec<_> = self
            .graph
            .nodes_iter()
            .filter(|(_, n)| !want.contains(&n.payload().0))
            .map(|(i, n)| (i, n.payload().0))
            .collect();
        for (i, id) in gone {
            self.graph.remove_node(i);
            self.built_for.retain(|t| *t != id);
            if let Some(sim) = self.sim.as_mut() {
                sim.remove(id);
            }
        }
        if self.selected.is_some_and(|id| !want.contains(&id)) {
            self.selected = None;
        }
        self.multi.retain(|id| want.contains(id));
        self.add(&shown);
        true
    }

    /// Adds to the graph the tasks of `shown` it does not hold, one by one: at the place the owner
    /// left the card in this tab, else near what it links to (`spot`). In the areas tab a card
    /// that comes back to its place disturbs nothing; a new one heats the force layout up.
    fn add(&mut self, shown: &Input) {
        let have: HashSet<u64> = self.built_for.iter().copied().collect();
        let areas = self.view == View::Areas;
        let mut fresh: Vec<u64> = Vec::new();
        for t in shown.nodes.iter().filter(|t| !have.contains(&t.id)) {
            let kept = self.layout.of(self.view).at.get(&t.id).copied();
            if kept.is_none() {
                fresh.push(t.id);
            }
            let at = match kept {
                Some((x, y)) => egui::pos2(x, y),
                None => self.spot(shown, t.id),
            };
            let n = model::add_task(&mut self.graph, shown, t, self.settings.title_chars);
            if let Some(node) = self.graph.node_mut(n) {
                node.set_location(at);
            }
            if let Some(sim) = self.sim.as_mut().filter(|_| areas) {
                sim.put(t.id, t.tags.clone(), t.projects.clone(), (at.x, at.y));
                if kept.is_none() {
                    sim.reheat();
                }
            }
            self.built_for.push(t.id);
        }
        self.wires_for = None;
        // a card that was never drawn belongs to a tree: the tree is drawn again with it
        if !areas {
            self.redraw(shown, &fresh, &fresh);
            self.group_projects(None);
        }
    }

    /// The trees of the drawn cards where they are now, each with its tasks.
    fn blocks(&self) -> Vec<(tree::Block, Vec<u64>)> {
        let at: HashMap<u64, egui::Pos2> = self
            .graph
            .nodes_iter()
            .map(|(_, n)| (n.payload().0, n.location()))
            .collect();
        let half = egui::Vec2::from(card::size()) / 2.0;
        model::forest(&self.input, |id| at.contains_key(&id))
            .into_iter()
            .map(|t| {
                let points: Vec<egui::Pos2> = t.ids.iter().map(|id| at[id]).collect();
                let r = egui::Rect::from_points(&points).expand2(half);
                let block = tree::Block {
                    key: t.ids[0],
                    project: t.project,
                    root: t.root,
                    extent: tree::Extent {
                        along: (r.min.x, r.max.x),
                        across: (r.min.y, r.max.y),
                    },
                };
                (block, t.ids)
            })
            .collect()
    }

    /// Where the first tree of the picture starts, across.
    fn top(&self) -> Option<f32> {
        let blocks = self.blocks();
        blocks
            .iter()
            .map(|(b, _)| b.extent.across.0)
            .reduce(f32::min)
    }

    /// The room between two trees.
    fn gaps(&self) -> tree::Gaps {
        let row = self.settings.row_gap;
        tree::Gaps {
            same: row,
            other: row.max(PROJECT_GAP),
        }
    }

    /// Puts the trees of each project together, the newest first (`tree::group`), whatever places
    /// are kept. Only on
    /// the whole picture: a filter, a replay and a graph without the closed tasks show parts of
    /// trees, and the places of the rest are kept too. Not with a card in the hand, and not before
    /// the first layout, which goes by project itself. The picture starts at `top`, or where its
    /// first tree does.
    fn group_projects(&mut self, top: Option<f32>) {
        let drawn = self.built_for.len() == self.input.nodes.len();
        if self.view != View::Tasks
            || !self.input.all
            || !drawn
            || self.replay.is_some()
            || self.grab.is_some()
            || (self.auto && self.relayout)
        {
            return;
        }
        let trees = self.blocks();
        let blocks: Vec<tree::Block> = trees.iter().map(|(b, _)| b.clone()).collect();
        let shifts = tree::group(&blocks, top, self.gaps());
        if shifts.is_empty() {
            return;
        }
        let of: HashMap<u64, f32> = trees
            .iter()
            .filter_map(|(b, ids)| shifts.get(&b.key).map(|by| (ids, *by)))
            .flat_map(|(ids, by)| ids.iter().map(move |id| (*id, by)))
            .collect();
        let nodes: Vec<_> = self
            .graph
            .nodes_iter()
            .map(|(i, n)| (i, n.payload().0))
            .collect();
        for (i, id) in nodes {
            if let (Some(n), Some(&by)) = (self.graph.node_mut(i), of.get(&id)) {
                n.set_location(n.location() + egui::vec2(0.0, by));
            }
        }
        self.wires_for = None;
    }

    /// The tree view draws again the trees that hold `touched` (a new card, an end of a link that
    /// came or went): the cards of each are laid out in levels from the top-left corner they had,
    /// and the other trees move across only as far as the grown one needs (`tree::clear`). The
    /// selection, the focus, the zoom, the pan and the places of every other card stay: this
    /// moves cards and nothing else. `fresh` are the cards with no place of their own yet.
    fn redraw(&mut self, shown: &Input, touched: &[u64], fresh: &[u64]) {
        if self.view != View::Tasks || touched.is_empty() {
            return;
        }
        let s = &self.settings;
        // along the levels is x, across them is y
        let (size_along, size_across) = (s.card_w, s.card_h);
        let (step_along, step_across) = (size_along + s.level_gap, size_across + s.row_gap);
        let gaps = self.gaps();
        let forest = model::forest(shown, |_| true);
        let order = model::order(shown);
        let mut at: HashMap<u64, (f32, f32)> = self
            .graph
            .nodes_iter()
            .map(|(_, n)| (n.payload().0, n.location().into()))
            .collect();
        let mut done: HashSet<u64> = HashSet::new();
        for &id in touched {
            if done.contains(&id) || !at.contains_key(&id) {
                continue;
            }
            let Some(model::Tree {
                project,
                root,
                ids: tree,
            }) = forest.iter().find(|t| t.ids.contains(&id)).cloned()
            else {
                continue;
            };
            done.extend(&tree);
            let members: HashSet<u64> = tree.iter().copied().collect();
            let kept: Vec<(f32, f32)> = tree
                .iter()
                .filter(|t| !fresh.contains(t))
                .map(|t| at[t])
                .collect();
            let others: Vec<(f32, f32)> = at
                .iter()
                .filter(|(t, _)| !members.contains(t))
                .map(|(_, p)| *p)
                .collect();
            let (a0, c0) = if kept.is_empty() {
                // a tree of new cards only, at the beginning of the levels: at the place of the
                // first tree of its project with an older root, which makes room for it; under the
                // last one when none is older, or under the rest when none is drawn
                let a = others.iter().map(|p| p.0).fold(f32::MAX, f32::min);
                let c = others.iter().map(|p| p.1).fold(f32::MIN, f32::max);
                let own = forest
                    .iter()
                    .filter(|t| t.project == project)
                    .flat_map(|t| &t.ids)
                    .filter(|t| !members.contains(t) && (done.contains(t) || !fresh.contains(t)))
                    .filter_map(|t| at.get(t))
                    .map(|p| p.1)
                    .reduce(f32::max);
                let older = forest
                    .iter()
                    .filter(|t| t.project == project && t.root < root)
                    .filter(|t| t.ids.iter().all(|t| done.contains(t) || !fresh.contains(t)))
                    .flat_map(|t| &t.ids)
                    .filter_map(|t| at.get(t))
                    .map(|p| p.1)
                    .reduce(f32::min);
                match older.or(own.map(|c| c + step_across)) {
                    Some(c) => (a, c),
                    None if others.is_empty() => (0.0, 0.0),
                    None => (a, c + size_across + gaps.other),
                }
            } else {
                (
                    kept.iter().map(|p| p.0).fold(f32::MAX, f32::min),
                    kept.iter().map(|p| p.1).fold(f32::MAX, f32::min),
                )
            };
            let prior: HashMap<u64, f32> = tree
                .iter()
                .filter(|t| !fresh.contains(t))
                .map(|t| (*t, at[t].1))
                .collect();
            let layers = tree::layers(&tree, &order, &prior);
            for (t, (level, slot)) in &layers {
                at.insert(
                    *t,
                    (a0 + *level as f32 * step_along, c0 + slot * step_across),
                );
            }
            let extent = |ids: &[u64], at: &HashMap<u64, (f32, f32)>| tree::Extent {
                along: (
                    ids.iter().map(|t| at[t].0).fold(f32::MAX, f32::min) - size_along / 2.0,
                    ids.iter().map(|t| at[t].0).fold(f32::MIN, f32::max) + size_along / 2.0,
                ),
                across: (
                    ids.iter().map(|t| at[t].1).fold(f32::MAX, f32::min) - size_across / 2.0,
                    ids.iter().map(|t| at[t].1).fold(f32::MIN, f32::max) + size_across / 2.0,
                ),
            };
            // the other trees, each by its smallest id
            let block = |t: &model::Tree| tree::Block {
                key: t.ids[0],
                project: t.project.clone(),
                root: t.root,
                extent: extent(&t.ids, &at),
            };
            let rest = forest.iter().filter(|t| t.ids[0] != tree[0]);
            let boxes: Vec<tree::Block> = rest
                .filter(|t| t.ids.iter().all(|t| at.contains_key(t)))
                .map(block)
                .collect();
            let fixed = tree::Block {
                key: tree[0],
                extent: extent(&tree, &at),
                project,
                root,
            };
            let shifts = tree::clear(&fixed, &boxes, gaps);
            for t in &forest {
                if let Some(d) = shifts.get(&t.ids[0]) {
                    for t in &t.ids {
                        if let Some(p) = at.get_mut(t) {
                            p.1 += d;
                        }
                    }
                }
            }
        }
        let nodes: Vec<_> = self
            .graph
            .nodes_iter()
            .map(|(i, n)| (i, n.payload().0))
            .collect();
        for (i, id) in nodes {
            if let (Some(n), Some((a, c))) = (self.graph.node_mut(i), at.get(&id)) {
                let to = egui::pos2(*a, *c);
                if n.location() != to {
                    n.set_location(to);
                }
            }
        }
        self.wires_for = None;
    }

    /// Where the card of the new task `id` goes. Tree view: one level right of the tasks it waits
    /// for (left of those that wait for it, else at the left edge under the rest), at the free
    /// place of that level nearest to its links. Areas view: the middle of its links.
    fn spot(&self, shown: &Input, id: u64) -> egui::Pos2 {
        let at: HashMap<u64, egui::Pos2> = self
            .graph
            .nodes_iter()
            .map(|(_, n)| (n.payload().0, n.location()))
            .collect();
        let order = model::order(shown);
        let near = |forward: bool| -> Vec<egui::Pos2> {
            order
                .iter()
                .filter_map(|(a, b)| match forward {
                    true if *b == id => at.get(a),
                    false if *a == id => at.get(b),
                    _ => None,
                })
                .copied()
                .collect()
        };
        let (preds, succs) = (near(true), near(false));
        let s = &self.settings;
        if self.view == View::Areas {
            let all: Vec<_> = preds.iter().chain(&succs).collect();
            return match all.len() {
                0 => egui::pos2(0.0, 0.0),
                n => {
                    let sum = all.iter().fold(egui::Vec2::ZERO, |v, p| v + p.to_vec2());
                    (sum / n as f32).to_pos2() + egui::vec2(1.0, 1.0)
                }
            };
        }
        // along the levels is x, across them is y
        let (step_along, step_across) = (s.card_w + s.level_gap, s.card_h + s.row_gap);
        let mean = |v: &[egui::Pos2]| v.iter().map(|p| p.y).sum::<f32>() / v.len() as f32;
        let (along, base) = if !preds.is_empty() {
            let a = preds.iter().map(|p| p.x).fold(f32::MIN, f32::max);
            (a + step_along, mean(&preds))
        } else if !succs.is_empty() {
            let a = succs.iter().map(|p| p.x).fold(f32::MAX, f32::min);
            (a - step_along, mean(&succs))
        } else if at.is_empty() {
            (0.0, 0.0)
        } else {
            let a = at.values().map(|p| p.x).fold(f32::MAX, f32::min);
            let c = at.values().map(|p| p.y).fold(f32::MIN, f32::max);
            (a, c + step_across)
        };
        let free = |c: f32| {
            at.values().all(|p| {
                (p.x - along).abs() >= step_along * 0.5 || (p.y - c).abs() >= step_across * 0.99
            })
        };
        let across = (0..400)
            .map(|k| {
                let d = ((k + 1) / 2) as f32 * step_across;
                base + if k % 2 == 1 { d } else { -d }
            })
            .find(|c| free(*c))
            .unwrap_or(base);
        egui::pos2(along, across)
    }

    /// Puts the zoom and the pan of the open tab back as the owner left them, when it has them.
    /// The kept pan is counted from the corner of the page and the pan of the library from the
    /// corner of the canvas, `corner`: the picture comes back where it was on the screen, whatever
    /// bars are open.
    fn put_frame(&self, ui: &mut egui::Ui, corner: egui::Pos2) {
        if let Some((zoom, x, y)) = self.layout.of(self.view).frame {
            let mut meta = MetadataFrame::new(None).load(ui);
            meta.zoom = zoom;
            meta.pan = egui::vec2(x, y) - corner.to_vec2();
            meta.save(ui);
        }
    }

    /// A bar that opens or closes moves the canvas, and the picture stays where it is on the
    /// screen. The pan is counted from the corner of the canvas, and the library adds the move
    /// of that corner to it in the frame it sees it, which takes the picture twice as far as the
    /// bar is wide: here the pan loses twice the move before the library looks.
    fn hold_picture(&mut self, ui: &mut egui::Ui, corner: egui::Pos2) {
        let Some(was) = self.origin.replace(corner) else {
            return;
        };
        if was != corner {
            let mut meta = MetadataFrame::new(None).load(ui);
            meta.pan -= 2.0 * (corner - was);
            meta.save(ui);
            if let Some(before) = &mut self.way.before {
                before.pan -= corner - was;
            }
        }
    }

    /// Takes the picture of this frame as the layout of the open tab: the zoom, the pan and the
    /// place of every drawn card. What changed waits in `LAYOUT` for the page to send it. A page
    /// with no card keeps nothing: there is no picture yet.
    fn keep_layout(&mut self, ui: &egui::Ui, corner: egui::Pos2) {
        let tags = self.view == View::Tags;
        let nothing = if tags {
            self.tag_view.tags.nodes.is_empty()
        } else {
            self.built_for.is_empty()
        };
        if nothing {
            return;
        }
        let meta = MetadataFrame::new(None).load(ui);
        let frame = layout::frame(meta.zoom, meta.pan.x + corner.x, meta.pan.y + corner.y);
        // the places of the tags follow from the tasks: they are not kept
        let drawn = self.graph.nodes_iter().filter(|_| !tags);
        let cards = drawn.map(|(_, n)| {
            let p = n.location();
            (n.payload().0, layout::place(p.x, p.y))
        });
        LAYOUT.with(|out| {
            self.layout
                .keep(self.view, frame, cards, &mut out.borrow_mut(), now_ms())
        });
    }

    /// With `fit` on, the view is fitted to the cards whenever one of them has moved: a card added
    /// by a replay, the force layout at work, a new layout, a card in the hand (every frame of the
    /// drag in which its place differs from the previous frame).
    fn fit_moved(&mut self, ui: &mut egui::Ui, rect: egui::Rect) {
        let cards = self.cards();
        let place = |(id, card): (&u64, &egui::Rect)| {
            let p = card.center();
            (*id, p.x as i32, p.y as i32)
        };
        let mut at: Vec<(u64, i32, i32)> = cards.iter().map(place).collect();
        at.sort_unstable();
        let only = self.fit_ids();
        let mut ids: Option<Vec<u64>> = only.as_ref().map(|o| o.iter().copied().collect());
        if let Some(ids) = ids.as_mut() {
            ids.sort_unstable();
        }
        let key = (at, ids);
        if key == self.fitted_for {
            return;
        }
        self.fitted_for = key;
        self.fit_view(ui, rect, only.as_ref());
    }

    /// What space and the `fit` box fit: None (every card) when nothing is picked, else the picks
    /// (the selection, the multiselect, the focus; never a hover) and their cones, whole as in
    /// `lit`. With a layer it is None: all of the layer. In the tab `tags` it is the selected tag and
    /// the ones it is joined to.
    fn fit_ids(&self) -> Option<HashSet<u64>> {
        if self.view == View::Tags {
            let v = &self.tag_view;
            return self.tag(&v.selected).map(|n| v.tags.near(n.id));
        }
        let picks = self.picks();
        if picks.is_empty() || !self.lifts.is_empty() {
            return None;
        }
        Some(model::cones(&self.input, &picks))
    }

    /// Sets the zoom and the pan so that the cards of `only` (every card with None) are in view,
    /// at most `MAX_FIT_ZOOM`. The cards stay painted: the library's own fit hides them for some
    /// frames.
    fn fit_view(&self, ui: &mut egui::Ui, rect: egui::Rect, only: Option<&HashSet<u64>>) {
        let cards = self.cards();
        let bounds = cards
            .iter()
            .filter(|(id, _)| only.is_none_or(|o| o.contains(id)))
            .map(|(_, card)| *card)
            .reduce(|a, b| a.union(b));
        let Some(b) = bounds else { return };
        let b = self.under_list(b, rect.size());
        let frame = focus::fit(b, rect.size(), MAX_FIT_ZOOM);
        let mut meta = MetadataFrame::new(None).load(ui);
        (meta.zoom, meta.pan) = (frame.zoom, frame.pan);
        meta.save(ui);
    }

    /// `bounds` with room over them for the list of the levels, which is over the top of the graph.
    fn under_list(&self, mut bounds: egui::Rect, size: egui::Vec2) -> egui::Rect {
        let rows = self.levels.saved().len() + 1;
        let zoom = focus::fit(bounds, size, MAX_FIT_ZOOM).zoom;
        bounds.min.y -= LAYERS_ROW * rows as f32 / zoom;
        bounds
    }

    /// Focuses the task `id`: it is the selection, its card is the focused one, and the view
    /// starts its flight to it at the time `now` of the page. A task that is not there is not focused.
    fn focus_on(&mut self, id: u64, now: f64) {
        if !self.input.nodes.iter().any(|t| t.id == id) {
            return;
        }
        self.show_tasks();
        if self.open_focus(BTreeSet::from([id]), None, now) {
            self.multi.clear();
            self.selected = Some(id);
            self.session_focus = None;
        }
    }

    /// Opens the level of a focus, or flies to it again when it is open; the picks of the filters go.
    /// Returns false when there are too many levels.
    fn open_focus(&mut self, ids: BTreeSet<u64>, session: Option<(u64, String)>, now: f64) -> bool {
        self.count_levels();
        let base = self.levels.data().is_none();
        let opened = self.levels.focus(ids, session, &self.input);
        if self.opened(opened, base, now) {
            self.filters.clear();
            self.filtered_by = self.filters.cut();
            return true;
        }
        false
    }

    /// Opens the level of the filter `cut`.
    fn open_filter(&mut self, cut: Cut, now: f64) -> bool {
        self.count_levels();
        let base = self.levels.data().is_none();
        if cut.pass(&self.input, self.levels.data()).is_empty() {
            self.notice = Some(("nothing matches in this level", now + NOTICE_SECS));
            return false;
        }
        let opened = self.levels.open(levels::By::Filter(cut), &self.input);
        self.opened(opened, base, now)
    }

    /// A level was opened, from the base when `base` is true: the view flies to it. When there are too
    /// many the page says so.
    fn opened(&mut self, opened: Result<(), levels::Full>, base: bool, now: f64) -> bool {
        if opened.is_err() {
            let text = "10 levels are the limit: go down one first";
            self.notice = Some((text, now + NOTICE_SECS));
            return false;
        }
        self.way.homing = false;
        self.unmarked = false;
        self.layer_pick = None;
        if self.view != View::Tags {
            if base && self.way.before.is_none() {
                self.way.before = self.eye;
            }
            self.fly(now);
        }
        true
    }

    /// The picks of the filters become a level. Nothing to pick, or nothing found, opens none.
    fn confirm(&mut self, now: f64) -> bool {
        self.way.due = None;
        let cut = self.filters.cut();
        if cut.is_empty() || !self.open_filter(cut, now) {
            return false;
        }
        self.filters.clear();
        true
    }

    /// The open levels and the picks over them become one saved layer, the base from then on. Nothing to pick,
    /// or nothing found, saves none.
    fn save_picks(&mut self, now: f64) -> bool {
        self.way.due = None;
        self.count_levels();
        let cut = self.filters.cut();
        if cut.is_empty() {
            return false;
        }
        if cut.pass(&self.input, self.levels.data()).is_empty() {
            self.notice = Some(("nothing matches in this level", now + NOTICE_SECS));
            return false;
        }
        let base = self.levels.data().is_none();
        let saved = self.levels.save(cut, now_secs(), &self.input);
        if !self.saved(saved, base, now) {
            return false;
        }
        self.filters.clear();
        true
    }

    /// The selected layers become one saved layer with this name, or the one that is saved already gets it. An
    /// empty name is the chips of its filters.
    fn save_layers(&mut self, name: &str, now: f64) {
        let Some((row, from, to)) = self.layer_picks() else {
            return;
        };
        self.layer_pick = None;
        let name = Some(name.trim().to_string()).filter(|n| !n.is_empty());
        match row {
            Some(id) if to == 0 => self.levels.rename(id, name),
            _ => {
                let to = (from, to);
                let saved = self.levels.merge(to, name, now_secs(), &self.input);
                self.saved(saved, false, now);
            }
        }
    }

    /// A layer was saved and is open: the view flies to it. The cards of a plan alone cannot be saved.
    fn saved(&mut self, saved: Result<(), levels::Passing>, base: bool, now: f64) -> bool {
        if saved.is_err() {
            let text = "a card of a plan has no task yet: it cannot be saved";
            self.notice = Some((text, now + NOTICE_SECS));
            return false;
        }
        self.session_landed = true;
        self.opened(Ok(()), base, now)
    }

    /// The selected chips of the list: their row, the first and the last. None when they are not there any more.
    fn layer_picks(&self) -> Option<(Option<u64>, usize, usize)> {
        let (row, a, b) = self.layer_pick?;
        let (from, to) = (a.min(b), a.max(b));
        let there = row.is_none_or(|id| self.levels.find(id).is_some());
        let base = self.levels.custom().map(|s| s.id);
        let levels = match row == base {
            true => self.levels.stack().len(),
            false => 0,
        };
        (there && to <= levels && (row.is_some() || from > 0)).then_some((row, from, to))
    }

    /// A click with shift on a chip of the list: it is selected, or the selection goes to it along its row. The
    /// base of every task is no layer to save.
    fn pick_layer(&mut self, row: Option<u64>, depth: usize) {
        if row.is_none() && depth == 0 {
            return;
        }
        self.layer_pick = match self.layer_pick.filter(|_| self.layer_picks().is_some()) {
            Some((of, a, b)) if of == row && (a, b) == (depth, depth) => None,
            Some((of, a, _)) if of == row => Some((row, a, depth)),
            _ => Some((row, depth, depth)),
        };
    }

    /// The saved layers that changed go to the server with the layout.
    fn keep_bases(&mut self) {
        let changed = self.levels.take_changed();
        if !changed.is_empty() {
            LAYOUT.with(|out| {
                self.layout
                    .set_bases(changed, &mut out.borrow_mut(), now_ms())
            });
        }
    }

    /// Another level is open after one was closed: the view flies to it, or at the base back to where it
    /// was before the first level.
    fn left(&mut self, now: f64) {
        self.way.homing = false;
        self.unmarked = false;
        self.layer_pick = None;
        if self.view == View::Tags {
            return;
        }
        if self.levels.data().is_some() {
            self.fly(now);
        } else if self.way.before.is_some() {
            self.fly(now);
            self.way.homing = true;
        } else {
            self.flight = None;
        }
    }

    /// Esc: the selection of the layers goes first, then the picks of the filters, then the open level. A clicked session with no card has no
    /// level, and is in focus until then.
    fn step_down(&mut self, now: f64) {
        if self.layer_picks().is_some() {
            self.layer_pick = None;
        } else if !self.filters.cut().is_empty() {
            self.filters.clear();
        } else if self.levels.data().is_some() {
            self.levels.down();
            self.session_landed = true;
            self.left(now);
        } else {
            self.session_landed = true;
        }
    }

    /// To the base, with no pick of the filters.
    fn go_base(&mut self, now: f64) {
        self.filters.clear();
        self.session_landed = true;
        if self.levels.data().is_some() {
            self.levels.base();
            self.left(now);
        }
    }

    /// The filter of the level `depth` is changed: its values are picks again, on the level below it.
    fn reopen(&mut self, depth: usize, now: f64) {
        let cut = self.levels.reopen(depth);
        self.filters.put(cut);
        self.left(now);
    }

    /// Counts the tasks of the levels again when the tasks or the day changed.
    fn count_levels(&mut self) {
        let key = (self.updates, now_secs() / 86400);
        if std::mem::replace(&mut self.levels_for, key) == key {
            return;
        }
        let was = self.levels.top().cloned();
        self.levels.refresh(&self.input, now_secs());
        let filter = |l: &levels::Level| matches!(l.by, levels::By::Filter(_));
        self.way.changed |= match (&was, self.levels.top()) {
            (Some(was), Some(top)) => filter(top) && was.set != top.set,
            // between the proposals and the tasks of a clicked session there is no card for a moment
            (Some(_), None) => self.session_focus.is_none() || self.session_landed,
            _ => false,
        };
    }

    /// The tasks in focus: the ones the open level focuses, none when a filter opened it.
    fn focus(&self) -> &BTreeSet<u64> {
        static NONE: BTreeSet<u64> = BTreeSet::new();
        match self.levels.top().map(|l| &l.by) {
            Some(levels::By::Focus { ids, .. }) => ids,
            _ => &NONE,
        }
    }

    /// The tasks whose cards have the golden border: the focused ones, until a click inside the layer.
    fn golden(&self) -> BTreeSet<u64> {
        let marked = (!self.unmarked).then(|| self.focus().clone());
        marked.unwrap_or_default()
    }

    /// The session whose tasks the open level focuses.
    fn level_session(&self) -> Option<u64> {
        match self.levels.top().map(|l| &l.by) {
            Some(levels::By::Focus { session, .. }) => session.as_ref().map(|s| s.0),
            _ => None,
        }
    }

    /// A task has no card in the tab `tags`: the tree opens for a focus.
    fn show_tasks(&mut self) {
        if self.view == View::Tags {
            self.set_view(View::Tasks);
        }
    }

    /// Starts a flight of the view to the focused tasks at the time `now` of the page. It changes
    /// no selection and no focus.
    fn fly(&mut self, now: f64) {
        self.held = false;
        self.flight = Some(Flight::new(now));
    }

    /// Focuses every task of the session `id`, with what its plan proposes and asks: they are the
    /// selection, their cards are the focused ones, and the view flies to them all.
    fn focus_session(&mut self, id: u64, now: f64) {
        self.show_tasks();
        self.session_landed = false;
        let cards = self.session_cards(id);
        // one with no card has no level: it is only the clicked one
        let session = (id, self.claude_of(id));
        if cards.is_empty() || self.open_focus(cards, Some(session), now) {
            self.pick_session(id);
        }
    }

    fn claude_of(&self, id: u64) -> String {
        self.session(id).map_or(String::new(), |s| s.claude.clone())
    }

    /// The cards of the session `id` become the selection.
    fn pick_session(&mut self, id: u64) {
        let cards = self.session_cards(id);
        // one task is the plain selection, as after a click
        self.selected = cards.first().copied().filter(|_| cards.len() == 1);
        self.multi = if cards.len() > 1 {
            cards
        } else {
            BTreeSet::new()
        };
        self.session_focus = Some(id);
        self.session_claude = self.claude_of(id);
    }

    /// The sessions in the levels go on, and so does the one of the card that was clicked: what it adds
    /// joins the selection, and its level unless the owner left it, with no flight. One whose id is gone may
    /// go on in an older one of its conversation (`successor`); else its tasks stay in focus without it.
    fn follow_session(&mut self) {
        let mut levels = std::mem::take(&mut self.levels);
        levels.follow(|id, claude| {
            let id = self.goes_on(id, claude)?;
            Some((id, self.claude_of(id), self.session_cards(id)))
        });
        self.levels = levels;
        self.count_levels();
        let Some(id) = self.session_focus else { return };
        let Some(id) = self.goes_on(id, &self.session_claude) else {
            self.session_focus = None;
            return;
        };
        self.pick_session(id);
        let cards = self.session_cards(id);
        if !self.session_landed && !cards.is_empty() && self.level_session() != Some(id) {
            // too many levels: it is only selected
            let session = Some((id, self.claude_of(id)));
            self.session_landed = self.levels.focus(cards, session, &self.input).is_err();
        }
    }

    /// The id of the session `id` now, or of the one that took its place.
    fn goes_on(&self, id: u64, claude: &str) -> Option<u64> {
        let there = self.session(id).map(|s| s.id);
        there.or_else(|| self.successor(claude))
    }

    /// The session that took the place of one whose id is gone: the last running one
    /// of the same Claude Code session, else its saved plan. One of the history is other work.
    fn successor(&self, claude: &str) -> Option<u64> {
        let same = |s: &&model::Session| !s.claude.is_empty() && s.claude == claude;
        let running = self.input.sessions.iter().rfind(same);
        let next = running.or_else(|| self.input.planned.iter().rfind(same));
        next.map(|s| s.id)
    }

    fn session(&self, id: u64) -> Option<&model::Session> {
        let mut all = self.input.all_sessions();
        all.find(|s| s.id == id)
    }

    /// The session in focus: the one whose tasks the open level focuses. A clicked one with no
    /// card has no level: it is in focus until the owner ends that (`step_down`). It is
    /// the one `session` finds: another of the history may have its id.
    fn focused_session(&self) -> Option<&model::Session> {
        let bare = |id: &u64| !self.session_landed && self.session_cards(*id).is_empty();
        let clicked = || self.session_focus.filter(bare);
        let level = self.level_session().filter(|_| !self.unmarked);
        self.session(level.or_else(clicked)?)
    }

    /// The cards of the session `id`; none for one the page does not know.
    fn session_cards(&self, id: u64) -> BTreeSet<u64> {
        self.session(id)
            .map_or(BTreeSet::new(), |s| model::session_cards(&self.input, s))
    }

    /// The clicked session has the right bar while its tasks are the selection. A level with no task has
    /// nothing to fly to.
    fn hold_focus(&mut self) {
        let picks = self.picks();
        let other = |id| self.session_cards(id) != picks;
        if self.session_focus.is_some_and(other) {
            self.session_focus = None;
        }
        if self.lifted().is_empty() && !self.way.homing {
            self.flight = None;
        }
    }

    /// The tasks the open level is about; none at the base.
    fn lifted(&self) -> BTreeSet<u64> {
        self.levels
            .top()
            .map(|l| l.up().clone())
            .unwrap_or_default()
    }

    /// Opens the level of the filters once a slider of the time has rested, at the time `now`. The other picks
    /// wait until the owner applies them: several values of a row widen each other on one level. The view
    /// follows a level that an update changed. Returns how long the slider still has to rest.
    fn settle(&mut self, now: f64) -> Option<f64> {
        if self.way.homing && self.flight.is_none() {
            // something else ended the way back
            self.way.stay();
        }
        if std::mem::take(&mut self.way.changed) && !self.held {
            self.left(now);
        }
        let f = &self.filters;
        let asked = match f.presets.any() {
            true => model::Span::default(),
            false => f.span,
        };
        if asked != self.way.asked {
            let moved = asked != model::Span::default();
            self.way.due = moved.then_some(now + FILTER_REST);
            self.way.asked = asked;
        }
        let left = self.way.due? - now;
        if left > 0.0 {
            return Some(left);
        }
        self.confirm(now);
        None
    }

    /// Esc, `r` and enter, when nothing else takes the keys: one level down, to the base, and the picks
    /// become a level. Ctrl+enter saves: the selected layers, once they have a name, else the picks. Esc in a replay ends only that.
    fn level_keys(&mut self, ctx: &egui::Context) {
        let (now, esc, reset) = ctx.input(|i| {
            let reset = i.key_pressed(egui::Key::R) && !i.modifiers.any();
            (i.time, i.key_pressed(egui::Key::Escape), reset)
        });
        if esc && self.replay.is_none() {
            self.step_down(now);
            ctx.request_repaint();
        }
        // a button that has the keyboard takes the enter for itself
        let free = ctx.memory(|m| m.focused().is_none());
        if free && ctrl_enter(ctx) {
            match self.layer_picks() {
                Some((Some(id), _, 0)) => {
                    let name = self.levels.find(id).and_then(|s| s.name.clone());
                    self.naming = Some(name.unwrap_or_default());
                }
                Some(_) => self.naming = Some(String::new()),
                None => {
                    self.save_picks(now);
                }
            }
            ctx.request_repaint();
        } else if free && ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
            self.confirm(now);
            ctx.request_repaint();
        }
        if reset {
            // the view is fitted, not taken back
            self.way.stay();
            self.go_base(now);
            if !self.levels.hidden().is_empty() {
                self.levels.hide(BTreeSet::new());
                self.wires_for = None;
            }
            ctx.request_repaint();
        }
    }

    /// The owner takes the view in the hand: the wheel or a pinch over the graph (a drag of the
    /// canvas does it too, see `ui`) end the flight where it is, and from then on the view does not
    /// follow the open level (`held`). Space ends the flight too, for it fits the view. A press only ends
    /// the flight: it may take a card, which does not move the view.
    fn take_view(&mut self, ui: &egui::Ui, rect: egui::Rect) {
        if self.levels.data().is_none() && self.way.before.is_none() {
            return;
        }
        let typed = ui.ctx().egui_wants_keyboard_input();
        let space = !typed && ui.input(|i| i.key_pressed(egui::Key::Space));
        let (press, zoom) = ui.input(|i| {
            let over = i.pointer.hover_pos().is_some_and(|p| rect.contains(p));
            let zoom = i.smooth_scroll_delta != egui::Vec2::ZERO || i.zoom_delta() != 1.0;
            (over && i.pointer.any_pressed(), over && zoom)
        });
        if press || zoom || space {
            self.flight = None;
            if zoom || space || self.way.homing {
                self.way.stay();
            }
        }
        if zoom || space {
            self.held = zoom;
        }
    }

    /// The view follows the tasks of the open level: when the card of one has moved since the last frame
    /// (the trees went in another order, a link came), or none of the cards is left and others are
    /// there (the proposals of a session became tasks), a flight to them starts at the time `now`.
    /// Not to a card in the hand, not on the ground of the areas and in a replay, where the cards move all the
    /// time, not with `fit` on, which follows the cards itself, and not once the owner has moved the
    /// view by hand.
    fn follow(&mut self, now: f64) {
        // the places stay noted while a session has no card, between its proposals and its tasks
        let ids = self.lifted();
        if ids.is_empty() {
            return;
        }
        // other tasks are followed now: they did not move
        let was = std::mem::replace(&mut self.focus_of, ids);
        let ids = &self.focus_of;
        if !was.is_empty()
            && self
                .input
                .nodes
                .iter()
                .any(|t| was.contains(&t.id) && !ids.contains(&t.id))
        {
            self.focus_at.clear();
        }
        let cards = self.cards().into_iter();
        let at: BTreeMap<u64, egui::Pos2> = cards
            .filter(|(id, _)| ids.contains(id))
            .map(|(id, card)| (id, card.center()))
            .collect();
        let was = std::mem::replace(&mut self.focus_at, at);
        let moved = self
            .focus_at
            .iter()
            .any(|(id, p)| was.get(id).is_some_and(|w| w.distance(*p) > 0.5));
        let others = !was.is_empty() && !was.keys().any(|id| self.focus_at.contains_key(id));
        // the cards of a layer stand still in both tabs, the ones of the areas do not
        let still = (!self.lifts.is_empty() || self.view == View::Tasks)
            && self.replay.is_none()
            && self.grab.is_none();
        if (moved || others) && still && !self.fit && !self.held {
            self.fly(now);
        }
    }

    /// Makes the layers of the open levels, or takes them away with the levels. One is made again when what
    /// it depends on changes; then its cards stay where they are, and a new one starts from
    /// their places on what is under it. The ground, `graph`, never changes by it. A replay has no layer,
    /// and the first layout of the ground comes before one.
    fn raise(&mut self, now: f64) {
        if self.view == View::Tags || self.replay.is_some() || self.unlaid {
            self.lifts.clear();
            self.motion = None;
        } else {
            self.count_levels();
            self.make_layers(now);
        }
        self.move_cards(now);
    }

    /// What the layers of the open levels depend on, the lowest first. A level with nothing drawn has no
    /// layer, and neither have the ones above it.
    fn lift_keys(&self) -> Vec<LiftKey> {
        let levels = self.levels.shown();
        if levels.is_empty() {
            return Vec::new();
        }
        // what the switch hides is not in a layer either
        let shown = self.shown_ids();
        let key = |l: &levels::Level| LiftKey {
            updates: self.updates,
            up: l.up().clone(),
            members: l.set.intersection(&shown).copied().collect(),
            settings: self.settings.clone(),
        };
        let keys = levels.into_iter().map(key);
        keys.take_while(|k| !k.members.is_empty()).collect()
    }

    /// The layer of `key` over cards that stand at `below`. The tasks it is about stay where they are in
    /// the layer `was` that it takes the place of, else at their places below.
    fn build_layer(
        &self,
        key: LiftKey,
        was: Option<&Lift>,
        below: &HashMap<u64, egui::Pos2>,
    ) -> Lift {
        let mut layer = model::only(&self.input, &key.members);
        let mut graph = model::build(&layer, self.settings.title_chars);
        // a task stands left of the one it blocks through folded tasks too
        layer
            .edges
            .extend(model::bridges(&self.input, &key.members));
        let s = &self.settings;
        let step = egui::vec2(s.card_w + s.level_gap, s.card_h + s.row_gap);
        let mut at = lift::places(&layer, below, step);
        let stay = |l: &Lift| -> HashMap<u64, egui::Pos2> {
            let both = l.key.up.intersection(&key.up);
            both.filter_map(|id| Some((*id, *l.at.get(id)?))).collect()
        };
        let mut fixed = was.map(stay).unwrap_or_default();
        if fixed.is_empty() {
            let own = key.up.iter();
            fixed = own.filter_map(|id| Some((*id, *below.get(id)?))).collect();
        }
        lift::anchor(&mut at, &fixed);
        let nodes: Vec<_> = graph
            .nodes_iter()
            .map(|(i, n)| (i, n.payload().0))
            .collect();
        for (i, id) in nodes {
            if let Some(n) = graph.node_mut(i) {
                n.set_location(at[&id]);
            }
        }
        let cards = route_cards(&placed(&graph));
        let wires = self.tree_wires(&cards, &key.members);
        Lift {
            key,
            at,
            graph,
            wires,
        }
    }

    /// The part of `raise` that makes the layers or takes them away, with the motion to the top one.
    fn make_layers(&mut self, now: f64) {
        let keys = self.lift_keys();
        if keys.iter().eq(self.lifts.iter().map(|l| &l.key)) {
            return;
        }
        let (mut air, shade) = (self.air(now), self.shade(now));
        let old = std::mem::take(&mut self.lifts);
        let (had, has) = (old.len(), keys.len());
        // the layers that go, and the one that is on the top now, have their cards where they stand
        for l in old.iter().skip(has.saturating_sub(1)).rev() {
            for (id, at) in &l.at {
                air.entry(*id).or_insert(Spot::up(*at));
            }
        }
        let ghosts: HashMap<_, _> = old.iter().flat_map(cards_of).collect();
        let top = old.last().map(|l| (l.key.clone(), l.at.clone()));
        let ground = self.ground();
        let mut same = true;
        let mut old = old.into_iter();
        for key in keys {
            let was = old.next();
            same &= was.as_ref().is_some_and(|l| l.key == key);
            let lift = match was {
                Some(was) if same => was,
                was => {
                    let below = self.lifts.last().map_or(&ground, |l| &l.at);
                    self.build_layer(key, was.as_ref(), below)
                }
            };
            self.lifts.push(lift);
        }
        // the graph under the top layer has no pointer over it
        unhover(&mut self.graph);
        if let Some((_, lower)) = self.lifts.split_last_mut() {
            lower.iter_mut().for_each(|l| unhover(&mut l.graph));
        }
        let Some((last, lower)) = self.lifts.split_last() else {
            // the cards go back to the ground, which has the page at once
            let none = HashMap::new();
            let mut down = Motion::new(&air, &none, &none, shade);
            down.start(now);
            (self.motion, self.ghosts) = (Some(down), ghosts);
            return;
        };
        let moved = top.as_ref().is_none_or(|(_, at)| *at != last.at);
        // the owner changed the picture of the layer: the view is fitted to it again
        let changed = |k: &LiftKey| k.updates == last.key.updates && k.up == last.key.up;
        let changed = moved && had == has && top.as_ref().is_some_and(|(k, _)| changed(k));
        // the same picture with other texts: the cards go on as they do
        if moved || had != has {
            // a card that stays in a lower layer is there already
            air.retain(|id, _| {
                last.at.contains_key(id) || !lower.iter().any(|l| l.at.contains_key(id))
            });
            // the shade over the layer that is the top one no more begins; the one over the one that is
            // the top one again was there
            let shade = match had.cmp(&has) {
                std::cmp::Ordering::Less if had > 0 => 0.0,
                std::cmp::Ordering::Greater => 1.0,
                _ => shade,
            };
            self.motion = Some(Motion::new(&air, &last.at, &self.rests(), shade));
            self.ghosts = ghosts;
        }
        // and so it is when the layer comes back with no flight of its own: after a change of tab,
        // at the end of a replay
        if (changed || had == 0) && self.flight.is_none() {
            self.fly(now);
        }
    }

    /// One frame of the motion: it starts when the flight to the layer begins its fit, for a task
    /// out of sight must be on the screen first, and the cards are put where they are now.
    fn move_cards(&mut self, now: f64) {
        let moved = self.motion.is_some();
        if let Some(m) = &mut self.motion {
            match self.flight.map(|f| f.fits_since()) {
                Some(None) => {}
                Some(Some(since)) => m.start(since),
                None => m.start(now),
            }
            if m.part(now) >= 1.0 {
                self.motion = None;
            }
        }
        let air = self.air(now);
        if self.motion.is_none() {
            self.ghosts.clear();
        }
        let seen = air.iter().map(|(id, s)| (*id, s.seen));
        card::set_seen(match self.lifts.last_mut() {
            Some(l) => {
                let nodes = l.graph.nodes_iter().map(|(i, n)| (i, n.payload().0));
                let nodes: Vec<_> = nodes.filter(|_| moved).collect();
                for (i, id) in nodes {
                    if let (Some(n), Some(s)) = (l.graph.node_mut(i), air.get(&id)) {
                        n.set_location(s.at);
                    }
                }
                seen.filter(|(_, s)| *s < 1.0).collect()
            }
            // the ground is drawn without the cards that are still in the air, and the folded ones
            None => {
                let folded = self.levels.hidden().iter();
                air.keys().chain(folded).map(|id| (*id, 0.0)).collect()
            }
        });
    }

    /// The places of the cards on the ground. A folded one keeps its place in the graph, and has none here.
    fn ground(&self) -> HashMap<u64, egui::Pos2> {
        let hidden = self.levels.hidden();
        let nodes = self.graph.nodes_iter();
        let nodes = nodes.filter(|(_, n)| !hidden.contains(&n.payload().0));
        nodes.map(|(_, n)| (n.payload().0, n.location())).collect()
    }

    /// The places of the cards under the top layer: in the highest layer that has them, else on the ground.
    fn rests(&self) -> HashMap<u64, egui::Pos2> {
        let mut out = self.ground();
        if let Some((_, lower)) = self.lifts.split_last() {
            out.extend(lower.iter().flat_map(|l| &l.at));
        }
        out
    }

    /// The cards of the top layer at the time `now`, and the ones on their way down.
    fn air(&self, now: f64) -> BTreeMap<u64, Spot> {
        match (&self.motion, self.lifts.last()) {
            (Some(m), _) => m.spots(&self.rests(), now),
            (None, Some(l)) => l.at.iter().map(|(id, p)| (*id, Spot::up(*p))).collect(),
            (None, None) => BTreeMap::new(),
        }
    }

    /// How dark the shade under the top layer is, 0 to 1.
    fn shade(&self, now: f64) -> f32 {
        let still = if self.lifts.is_empty() { 0.0 } else { 1.0 };
        self.motion.as_ref().map_or(still, |m| m.shade(now))
    }

    /// How much of the wires of the layer is seen: they are routed for the places the cards go to,
    /// and come when the cards are nearly there.
    fn wires_seen(&self, now: f64) -> f32 {
        let part = self.motion.as_ref().filter(|_| !self.lifts.is_empty());
        part.map_or(1.0, |m| ((m.part(now) - 0.6) / 0.4).clamp(0.0, 1.0))
    }

    /// The graph the owner looks at and clicks: the top layer, else the ground.
    fn front(&self) -> &TaskGraph {
        self.lifts.last().map_or(&self.graph, |l| &l.graph)
    }

    /// The places of the drawn cards on the canvas: of the tasks, or of the tags in their tab. With
    /// a layer it is the cards of the layer, where they stand when they do not move.
    fn cards(&self) -> HashMap<u64, egui::Rect> {
        match (self.view, self.lifts.last()) {
            (View::Tags, _) => placed(&self.tag_view.graph),
            (_, None) => {
                let mut cards = self.on_ground();
                cards.retain(|id, _| !self.levels.hidden().contains(id));
                cards
            }
            (_, Some(l)) => {
                let size = egui::Vec2::from(card::size());
                let card = |at: &egui::Pos2| egui::Rect::from_center_size(*at, size);
                l.at.iter().map(|(id, at)| (*id, card(at))).collect()
            }
        }
    }

    /// The page is at the ground of the tab `areas`: its tasks are nodes, and the pointer is on them.
    fn on_nodes(&self) -> bool {
        self.view == View::Areas && self.lifts.is_empty()
    }

    /// The size of what is drawn on the ground for a task: a node in the tab `areas`, else a card. In a layer it
    /// is always a card.
    fn ground_size(&self) -> egui::Vec2 {
        match self.view {
            View::Areas => egui::Vec2::splat(card::NODE),
            View::Tasks | View::Tags => card::size().into(),
        }
    }

    /// The cards or the nodes of the ground where they are on the canvas.
    fn on_ground(&self) -> HashMap<u64, egui::Rect> {
        placed_as(&self.graph, self.ground_size())
    }

    /// The bounds a flight goes by: of the focused tasks, which must be on the screen first, and of
    /// these with their cones (the layer), which the view is fitted to. While the cards wait
    /// to go up the focused ones are where they wait. None when nothing of it is drawn.
    fn flight_bounds(&self) -> Option<(egui::Rect, egui::Rect)> {
        let cards = self.cards();
        let of = |ids: &mut dyn Iterator<Item = &u64>, cards: &HashMap<u64, egui::Rect>| {
            let cards = ids.filter_map(|id| cards.get(id).copied());
            cards.reduce(|a, b| a.union(b))
        };
        let up = self.lifted();
        let near = self.levels.data()?;
        let waits = self.motion.as_ref().is_some_and(|m| m.waits());
        let task = if waits {
            let front = self.lifts.last().map(|l| placed(&l.graph));
            of(&mut up.iter(), &front.unwrap_or_else(|| self.on_ground()))
        } else {
            of(&mut up.iter(), &cards)
        };
        Some((task?, of(&mut near.iter(), &cards)?))
    }

    /// One frame of the flight to the focused tasks: the two frames it goes to are counted from
    /// the view the flight started on and the places the cards have now (`flight_bounds`), and the
    /// view is put where the flight is at this time.
    fn step_flight(&mut self, ui: &mut egui::Ui, rect: egui::Rect) {
        let Some(mut flight) = self.flight else {
            return;
        };
        let home = self.way.before.filter(|_| self.way.homing);
        // a new focus has no layer yet: the flight starts when it has
        let waits = |l: &Lift| l.key.up != self.lifted();
        if home.is_none() && self.lifts.last().is_some_and(waits) && !self.lifted().is_empty() {
            ui.ctx().request_repaint();
            return;
        }
        let bounds = self.flight_bounds();
        // the task is not drawn: there is nowhere to fly
        if home.is_none() && bounds.is_none() {
            self.flight = None;
            return;
        }
        let size = rect.size();
        let mut meta = MetadataFrame::new(None).load(ui);
        let view = Frame {
            zoom: meta.zoom,
            pan: meta.pan,
        };
        let start = flight.start(view);
        let targets = match (home, bounds) {
            (None, Some((task, close))) => {
                let close = self.under_list(close, size);
                focus::targets(start, task, close, size, MAX_FIT_ZOOM)
            }
            _ => [start, home.unwrap_or(start)],
        };
        let (frame, over) = flight.step(ui.input(|i| i.time), view, targets, size);
        (meta.zoom, meta.pan) = (frame.zoom, frame.pan);
        meta.save(ui);
        self.flight = (!over).then_some(flight);
        if over && home.is_some() {
            self.way.stay();
        }
        // the frames of the flight come one after another, with no input to wake the page
        ui.ctx().request_repaint();
    }

    /// The drag of a card, kept here and not in `egui_graphs`: the library sets the centre of a
    /// dragged card to the pointer inside `show`, in the frame that paints it, so a click would
    /// show the card centred on the pointer while the button is down. Here the card keeps its
    /// offset to the pointer from the press: a click never moves it, a drag moves it with the hand.
    /// Runs before the graph is shown; the `dragged` flag keeps the library from panning.
    /// A card of a layer stands where its layout says: it is not taken, and a drag pans the view.
    fn grab_card(&mut self, ui: &egui::Ui, rect: egui::Rect) {
        if !self.lifts.is_empty() && self.grab.is_none() {
            return;
        }
        let (pointer, pressed, down) = ui.input(|i| {
            (
                i.pointer.hover_pos(),
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
            )
        });
        let meta = MetadataFrame::new(None).load(ui);
        let at = pointer.map(|p| (p - rect.min - meta.pan) / meta.zoom);
        if pressed && self.grab.is_none() {
            let over_page = pointer.is_some_and(|p| {
                rect.contains(p) && ui.ctx().layer_id_at(p) == Some(ui.layer_id())
            });
            let size = self.ground_size();
            let hit = at.filter(|_| over_page).and_then(|at| {
                let nodes = self.graph.nodes_iter();
                let hidden = self.levels.hidden();
                let nodes = nodes.filter(|(_, n)| !hidden.contains(&n.payload().0));
                let top = nodes.filter(|(_, n)| {
                    egui::Rect::from_center_size(n.location(), size).contains(at.to_pos2())
                });
                top.last()
                    .map(|(i, n)| (i, n.payload().0, n.location().to_vec2() - at))
            });
            if let Some((index, id, offset)) = hit {
                self.grab = Some((id, offset));
                self.grab_top = self.top();
                if let Some(n) = self.graph.node_mut(index) {
                    n.set_dragged(true);
                }
            }
        }
        let Some((id, offset)) = self.grab else {
            return;
        };
        let index = self
            .graph
            .nodes_iter()
            .find(|(_, n)| n.payload().0 == id)
            .map(|(i, _)| i);
        let Some(index) = index else {
            self.grab = None;
            return;
        };
        if !down || at.is_none() && !pressed {
            self.grab = None;
            if let Some(n) = self.graph.node_mut(index) {
                n.set_dragged(false);
            }
            // the first tree may be the one that was dragged: the others stay where they are
            let top = self.grab_top.take();
            self.group_projects(top);
        } else if let Some(at) = at {
            if let Some(n) = self.graph.node_mut(index) {
                n.set_location((at + offset).to_pos2());
            }
        }
    }

    /// The replay: `P` starts it on the tasks shown now, Esc stops it, a new search ends it. A task
    /// is revealed after a pause proportional to its id gap to the previous one, capped.
    fn step_replay(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        if self.replay.is_some() && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.replay = None;
            return;
        }
        if self.view != View::Tags
            && !ctx.egui_wants_keyboard_input()
            && ctx.input(|i| i.key_pressed(egui::Key::P) && !i.modifiers.any())
        {
            self.replay = None;
            let mut order: Vec<u64> = self.shown().nodes.iter().map(|t| t.id).collect();
            order.sort_unstable();
            if !order.is_empty() {
                self.replay = Some(Replay {
                    order,
                    shown: 0,
                    next_at: now,
                    set: self.filters.cut(),
                });
            }
        }
        let set = self.filters.cut();
        let Some(r) = &mut self.replay else { return };
        // the set it ran on changed: the replay ends
        if r.set != set {
            self.replay = None;
            return;
        }
        while r.shown < r.order.len() && now >= r.next_at {
            r.shown += 1;
            if r.shown < r.order.len() {
                r.next_at += model::replay_delay(r.order[r.shown] - r.order[r.shown - 1]);
            }
        }
        if r.shown >= r.order.len() {
            // the replay ends a frame after the last task is revealed, when the graph holds it
            // too: ending it earlier would make the graph rebuild and refit for that last card
            if self.built_for.len() == r.order.len() {
                self.replay = None;
            } else {
                ctx.request_repaint();
            }
        } else {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(
                (r.next_at - now).max(0.0),
            ));
        }
    }

    /// Builds the graph of the drawn tasks again. The cards go where the owner left them in this
    /// tab, and the ones that were never drawn near what they link to. Only when no card has a
    /// kept place (the first picture of the tab, or after a reset) does the layout of the tab
    /// place them; and only a tab with no zoom of its own yet is fitted to the screen.
    fn rebuild(&mut self) {
        if self.view == View::Tags {
            // its cards are laid out when they are drawn (`build_tags`)
            if self.layout.of(self.view).frame.is_none() && !self.input.nodes.is_empty() {
                self.fit_once = 3;
                self.fit_all = true;
            }
            self.relayout = true;
            self.tag_view.built_for = None;
            return;
        }
        let shown = self.shown();
        let areas = self.view == View::Areas;
        let kept = self.layout.of(self.view);
        if kept.frame.is_none() && !shown.nodes.is_empty() {
            self.fit_once = 3;
            self.fit_all = true;
            self.fit_settling = areas;
        }
        let at: HashMap<u64, (f32, f32)> = shown
            .nodes
            .iter()
            .filter_map(|t| kept.at.get(&t.id).map(|p| (t.id, *p)))
            .collect();
        self.relayout = true;
        self.auto = at.is_empty();
        self.sim = None;
        self.wires_for = None;
        if self.auto {
            // the library lays the trees out in the order of the tasks: a project after another
            let ordered = if areas {
                shown.clone()
            } else {
                model::by_project(shown.clone())
            };
            self.graph = model::build(&ordered, self.settings.title_chars);
            self.built_for = shown.nodes.iter().map(|t| t.id).collect();
        } else {
            let placed = model::only(&shown, &at.keys().copied().collect());
            self.graph = model::build(&placed, self.settings.title_chars);
            let nodes: Vec<_> = self
                .graph
                .nodes_iter()
                .map(|(i, n)| (i, n.payload().0))
                .collect();
            for (i, id) in nodes {
                if let (Some(n), Some((x, y))) = (self.graph.node_mut(i), at.get(&id)) {
                    n.set_location(egui::pos2(*x, *y));
                }
            }
            self.built_for = placed.nodes.iter().map(|t| t.id).collect();
            if areas {
                // the force layout starts where the owner left the cards, and at rest
                self.sim = Some(areas::Sim::resting(&placed, card::ROOM.0, &at));
            }
            self.add(&shown);
        }
        if self
            .selected
            .is_some_and(|id| !shown.nodes.iter().any(|t| t.id == id))
        {
            self.selected = None;
        }
        let known: HashSet<u64> = shown.nodes.iter().map(|t| t.id).collect();
        self.multi.retain(|id| known.contains(id));
    }

    /// The picked tasks: the multiselect, else the selected one.
    fn picks(&self) -> BTreeSet<u64> {
        if self.multi.is_empty() {
            self.selected.into_iter().collect()
        } else {
            self.multi.clone()
        }
    }

    /// A click on a task: with `add` it toggles the task in the multiselect, else it is the one
    /// selected. The open level stays.
    fn click(&mut self, id: u64, add: bool) {
        self.session_focus = None;
        if !add {
            self.multi.clear();
            self.selected = Some(id);
            return;
        }
        if self.multi.is_empty() {
            self.multi.extend(self.selected);
        }
        if !self.multi.remove(&id) {
            self.multi.insert(id);
            self.selected = Some(id);
        } else if self.selected == Some(id) {
            self.selected = self.multi.last().copied();
        }
        // one task is the plain selection, none is no selection
        if self.multi.len() <= 1 {
            self.selected = self.multi.iter().next().copied();
            self.multi.clear();
        }
    }

    /// The context menu of a task, at the pointer. `asked` is a right click in this frame: on the card of a
    /// task, or on none, which closes the menu. A card of a plan has no menu: it is in no `tf.md` yet.
    fn menu_ui(&mut self, ui: &egui::Ui, graph: &egui::Response, asked: Option<Option<u64>>) {
        if let Some(card) = asked {
            let real = |id: &u64| {
                let mut nodes = self.input.nodes.iter();
                nodes.any(|t| t.id == *id && t.plan.is_none())
            };
            self.menu = card.filter(real);
        }
        let task = self.input.nodes.iter().find(|t| Some(t.id) == self.menu);
        let set = match (asked, task) {
            (Some(_), Some(_)) => Some(egui::SetOpenCommand::Bool(true)),
            (_, None) => Some(egui::SetOpenCommand::Bool(false)),
            _ => None,
        };
        let popup = egui::Popup::context_menu(graph).open_memory(set);
        let asked = popup.show(|ui| {
            let Some(t) = task else {
                return (None, None);
            };
            let link = Self::new_linked_ui(ui, t);
            ui.separator();
            (link, self.cones_ui(ui, t.id))
        });
        let Some((link, fold)) = asked.map(|a| a.inner) else {
            self.menu = None;
            return;
        };
        if let (Some(link), Some(t)) = (link, task) {
            let (id, root) = (t.id, t.root.clone());
            let root = match self.input.roots.contains(&root) {
                true => root,
                false => self.main_project(ui, graph.rect),
            };
            self.new_task.open_linked(root, link, id);
            ui.ctx().request_repaint();
        }
        if let (Some((side, unfold)), Some(id)) = (fold, self.menu) {
            self.fold(&model::half(&self.input, id, side), unfold);
            ui.ctx().request_repaint();
        }
    }

    /// The block `cones` of the menu of the task `id`: a button for each half of its cones. Returns the half
    /// that was clicked, and whether it is to be unfolded.
    fn cones_ui(&self, ui: &mut egui::Ui, id: u64) -> Option<(Side, bool)> {
        ui.label(RichText::new("cones").small().color(colors().muted));
        let mut out = None;
        let sides = [
            (
                Side::Left,
                "left",
                "what blocks this task",
                "nothing blocks this task",
            ),
            (
                Side::Right,
                "right",
                "what this task blocks",
                "this task blocks nothing",
            ),
        ];
        for (side, name, what, none) in sides {
            let cone = self.levels.cone(id, side, &self.input);
            let (text, unfold) = match cone {
                Cone::Folded(n) => (format!("unfold {name} cone ({n})"), true),
                Cone::Open(n) => (format!("fold {name} cone ({n})"), false),
                Cone::Held | Cone::Empty => (format!("fold {name} cone"), false),
            };
            let why = match cone {
                Cone::Held => "all of it is what the layer is about, which stays",
                _ => none,
            };
            let on = matches!(cone, Cone::Folded(_) | Cone::Open(_));
            let hint = match unfold {
                true => format!("show {what}, directly or through others"),
                false => format!("hide {what}, directly or through others"),
            };
            let r = ui.add_enabled(on, egui::Button::new(text));
            if r.on_hover_text(hint).on_disabled_hover_text(why).clicked() {
                out = Some((side, unfold));
            }
        }
        out
    }

    /// Shows or hides the tasks `ids` in the open level, or at the base. A pick that is hidden goes.
    fn fold(&mut self, ids: &BTreeSet<u64>, unfold: bool) {
        match unfold {
            true => self.levels.unfold(ids, &self.input),
            false => self.levels.fold(ids, &self.input),
        }
        self.wires_for = None;
        self.multi.retain(|id| self.levels.shows(*id));
        if self.selected.is_some_and(|id| !self.levels.shows(id)) {
            self.selected = self.multi.last().copied();
        }
    }

    /// The bridge under the pointer at `at` of the page: the two tasks it joins. Not under a card.
    fn bridge_at(
        &self,
        at: egui::Pos2,
        area: egui::Rect,
        meta: &MetadataFrame,
    ) -> Option<(u64, u64)> {
        if !self.settings.wires || self.front().hovered_node().is_some() {
            return None;
        }
        let wires = self.lifts.last().map_or(&self.wires, |l| &l.wires);
        let p = meta.screen_to_canvas_pos(at - area.left_top().to_vec2());
        let far = |w: &route::Wire| route::distance(&w.points, (p.x, p.y));
        let near = wires.iter().filter(|w| w.bridge).map(|w| (far(w), w));
        let (far, w) = near.min_by(|a, b| a.0.total_cmp(&b.0))?;
        (far * meta.canvas_to_screen_size(1.0) <= BRIDGE_REACH).then_some((w.from, w.to))
    }

    /// Says what a bridge under the pointer hides, and unfolds it at a double click. Returns whether one is
    /// there: a click on it is no click on empty space.
    fn bridge_ui(&mut self, ui: &egui::Ui, graph: &egui::Response, meta: &MetadataFrame) -> bool {
        let at = graph.hover_pos();
        let Some((a, b)) = at.and_then(|p| self.bridge_at(p, graph.rect, meta)) else {
            return false;
        };
        let mut ids = model::between(&self.input, a, b);
        ids.retain(|id| !self.levels.shows(*id));
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        let hint = match ids.len() {
            1 => "1 task between: double click unfolds it".to_string(),
            n => format!("{n} tasks between: double click unfolds them"),
        };
        graph.clone().on_hover_text_at_pointer(hint);
        if graph.double_clicked() {
            self.fold(&ids, true);
            ui.ctx().request_repaint();
        }
        true
    }

    /// The block `new task` of the menu of the task `t`. Returns how the task that is asked for is linked with it.
    fn new_linked_ui(ui: &mut egui::Ui, t: &model::Task) -> Option<Link> {
        ui.label(RichText::new("new task").small().color(colors().muted));
        let closed = matches!(t.state, model::State::Done | model::State::Rip);
        let mut link = None;
        let prev = ui.add_enabled(!closed, egui::Button::new("new prev"));
        let prev = prev
            .on_hover_text("a task that is done first: it blocks this one")
            .on_disabled_hover_text("this task is closed: nothing blocks it any more");
        if prev.clicked() {
            link = Some(Link::Before);
        }
        let next = ui.button("new next");
        let says = "a task that is done after: this one blocks it";
        if next.on_hover_text(says).clicked() {
            link = Some(Link::After);
        }
        link
    }

    /// Says what the icon and the badge of the card under the pointer are. Returns the task whose icon
    /// is there: a click copies its id, and is no click on the card.
    fn spot_ui(&self, ui: &egui::Ui, graph: &egui::Response, meta: &MetadataFrame) -> Option<u64> {
        if self.on_nodes() {
            return None;
        }
        let at = graph.hover_pos()?;
        let front = self.front();
        let node = front.hovered_node().and_then(|i| front.node(i))?;
        let id = node.payload().0;
        let z = meta.canvas_to_screen_size(1.0);
        // the graph view counts from its own corner, as in `on_canvas`
        let corner = graph.rect.left_top().to_vec2();
        let middle = meta.canvas_to_screen_pos(node.location()) + corner;
        let size = egui::Vec2::from(card::size()) * z;
        let rect = egui::Rect::from_center_size(middle, size);
        match card::spot(ui.ctx(), rect, z, id, at)? {
            card::Spot::Copy => {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Copy);
                let hint = format!("copy the id {id}");
                graph.clone().on_hover_text_at_pointer(hint);
                Some(id)
            }
            card::Spot::Badge => {
                let task = self.input.nodes.iter().find(|t| t.id == id)?;
                if task.kind != model::Kind::Task {
                    graph.clone().on_hover_text_at_pointer(task.kind.name());
                }
                None
            }
        }
    }

    /// The task whose id was copied a moment ago, if one was.
    fn copied_task(&self, ctx: &egui::Context) -> Option<u64> {
        let now = ctx.input(|i| i.time);
        let copied = self.copied.borrow();
        let (what, _) = copied.as_ref().filter(|(_, at)| now - at < 1.5)?;
        // a frame with no input takes the check mark off
        ctx.request_repaint_after(std::time::Duration::from_millis(300));
        what.parse().ok()
    }

    /// Hands a change of the picks to the page, which sends it to the server.
    fn publish_picks(&mut self) {
        let now = self.picks();
        if now != self.published {
            PICK.with(|p| *p.borrow_mut() = Some(now.iter().copied().collect()));
            self.published = now;
        }
    }

    /// The picks, the task of a hovered link and the ones of a hovered session card: the tasks that
    /// look selected. Only the looks use it; everything else goes by `picks`.
    fn marked(&self) -> BTreeSet<u64> {
        &self.picks() | &self.hovered()
    }

    /// The tasks under the pointer: of a card, of a link, of a session card; and the one of the open menu.
    fn hovered(&self) -> BTreeSet<u64> {
        let mut out = BTreeSet::from_iter(self.links.hover.get());
        out.extend(self.card_hover);
        out.extend(self.menu);
        if let Some(id) = self.session_hover.get() {
            out.extend(self.session_cards(id));
        }
        out
    }

    /// A link to the task `id`: while the pointer is on it the card of the task looks selected
    /// (`Links`) and its card is beside the pointer; with `preview` the right bar shows the task too (`link_preview`). `word`
    /// stands before it: what is said of the task and is no link. The link has
    /// the colour of a link whatever the state is, faded for a task that is closed or in the backlog.
    fn task_link(
        &self,
        ui: &mut egui::Ui,
        word: Option<Word>,
        text: RichText,
        id: u64,
        preview: bool,
    ) -> egui::Response {
        let task = self.input.nodes.iter().find(|t| t.id == id);
        let text = text.color(refs::link_color(task.is_some_and(refs::rests)));
        let r = if let Some(word) = word {
            let row = ui.horizontal_wrapped(|ui| {
                // a row of signs around it has a smaller gap
                ui.spacing_mut().item_spacing.x = 6.0;
                if word.check {
                    progress::sign(ui, model::How::Done, 12.0);
                }
                ui.label(word.text);
                ui.link(text)
            });
            row.inner
        } else {
            ui.link(text)
        };
        if r.hovered() {
            self.links.hover.set(Some(id));
            if preview {
                self.link_preview.set(Some(id));
            }
        }
        refs::hover_card(&r, &self.input, id);
        r
    }

    /// A line of text, which wraps, with the ids of tasks in it as links.
    fn line(&self, ui: &mut egui::Ui, text: &str, look: impl Fn(RichText) -> RichText) {
        self.links.line(ui, &self.input, text, look);
    }

    /// The task whose details the right bar shows: a hovered card, else the task of a hovered
    /// link of a session card, else the selected one. A hover only borrows the bar: the
    /// selection, the multiselect and the focus stay, and come back when it ends.
    fn shown_details(&self) -> Option<u64> {
        self.card_hover
            .or(self.link_preview.get())
            .or(self.selected)
    }

    /// A hover borrows the right bar (`shown_details`).
    fn previewing(&self) -> bool {
        self.card_hover.is_some()
            || self.link_preview.get().is_some()
            || self.tag_view.hover.is_some()
    }

    /// The session whose summary the right bar shows: the one of a hovered card, else the one of
    /// the clicked card; none while the hover of a task has the bar.
    fn shown_session(&self) -> Option<&model::Session> {
        let id = self.session_hover.get().or(self.session_focus)?;
        self.session(id).filter(|_| !self.previewing())
    }

    /// The tasks that stay lit while the rest is faded, None when nothing is faded: the highlight
    /// of the cli, else the whole cones of the picks and of what is hovered, whatever the filters
    /// say, else the filtered set, when the filters leave a task out. A task that is not drawn
    /// (`shown_ids`) stays so.
    fn lit(&self) -> Option<HashSet<u64>> {
        if !self.cli_highlight.is_empty() {
            return Some(self.cli_highlight.clone());
        }
        let marked = self.marked();
        if !marked.is_empty() {
            return Some(model::cones(&self.input, &marked));
        }
        let mut filtered = self.filtered();
        if self.filters.cut().is_empty() {
            self.drop_faded(&mut filtered);
        }
        (filtered.len() < self.input.nodes.len()).then_some(filtered)
    }

    /// What stays lit in the levels under the open one: the tasks of the open level. No hover, no pick and no
    /// filter that is still picked changes it, for these levels are a background.
    fn rest_lit(&self) -> Option<HashSet<u64>> {
        if !self.cli_highlight.is_empty() {
            return Some(self.cli_highlight.clone());
        }
        let mut data = self.levels.data().cloned()?;
        self.drop_faded(&mut data);
        Some(data)
    }

    /// Takes out what is unfolded in the open level and passes no filter of the open levels.
    fn drop_faded(&self, ids: &mut HashSet<u64>) {
        if let Some(l) = self.levels.top() {
            ids.retain(|id| !l.faded.contains(id));
        }
    }

    /// A click on a tag chip of the details: a level of this tag opens. It is one value, with nothing to pick
    /// beside it. The selection goes.
    fn filter_by_tag(&mut self, tag: String, now: f64) {
        let tags = Values::new(BTreeSet::from([tag]), false);
        let cut = Cut {
            tags,
            ..Default::default()
        };
        self.filter_by(cut, now);
    }

    /// A click on a path chip of the details: a level of this project opens.
    fn filter_by_project(&mut self, project: String, now: f64) {
        let projects = Values::new(BTreeSet::from([project]), false);
        let cut = Cut {
            projects,
            ..Default::default()
        };
        self.filter_by(cut, now);
    }

    fn filter_by(&mut self, cut: Cut, now: f64) {
        if self.open_filter(cut, now) {
            self.unpick();
        }
    }

    /// A selection is transient: a change of any filter (the text of the search,
    /// the tags, the projects, a chip of the states, a slider of the time, what is
    /// drawn) drops the selected task and the multiselect. It closes no level. A task
    /// picked after that stays until the next change.
    fn drop_picks(&mut self) {
        let key = self.filters.cut();
        if key != self.filtered_by {
            self.filtered_by = key;
            self.unpick();
        }
    }

    /// Nothing is selected any more.
    fn unpick(&mut self) {
        self.tag_view.selected = None;
        self.selected = None;
        self.multi.clear();
        self.session_focus = None;
    }

    /// The plain mouse wheel zooms the graph around the pointer; ctrl+wheel and the pinch are
    /// left to the graph view. The wheel is consumed so that nothing else scrolls with it.
    fn wheel_zoom(&self, ui: &mut egui::Ui) {
        let Some(pointer) = ui.input(|i| i.pointer.hover_pos()) else {
            return;
        };
        let rect = ui.max_rect();
        if !rect.contains(pointer) || ui.input(|i| i.modifiers.command || i.zoom_delta() != 1.0) {
            return;
        }
        let wheel = ui.input(|i| i.smooth_scroll_delta.y);
        if wheel == 0.0 {
            return;
        }
        ui.input_mut(|i| i.smooth_scroll_delta = egui::Vec2::ZERO);
        let mut meta = MetadataFrame::new(None).load(ui);
        let zoom = meta.zoom * (wheel * WHEEL_ZOOM_SPEED).exp();
        let at = pointer - rect.left_top();
        let on_canvas = (at - meta.pan) / meta.zoom;
        meta.pan = at - on_canvas * zoom;
        meta.zoom = zoom;
        meta.save(ui);
    }

    /// Colours the cards and marks the selected ones, by the state each is in.
    fn paint(&mut self) {
        let (lit, picks) = (self.lit(), self.marked());
        let rest = self.rest_lit();
        let focus = self.golden();
        let input = &self.input;
        let lower = self.lifts.iter_mut().map(|l| &mut l.graph);
        let mut graphs: Vec<_> = std::iter::once(&mut self.graph).chain(lower).collect();
        // only the open level, the last one, reacts to the pointer and to the picks
        if let Some(top) = graphs.pop() {
            model::paint(top, input, &focus, &picks, lit.as_ref());
        }
        for g in graphs {
            model::paint(g, input, &focus, &BTreeSet::new(), rest.as_ref());
        }
        card::set_focused(focus);
        card::set_nodes(self.on_nodes());
        let waits = |t: &&model::Task| {
            let of = t.plan.as_ref();
            of.is_some_and(|p| p.awaits != model::Awaits::No)
        };
        let waiting = self.input.nodes.iter().filter(waits).map(|t| t.id);
        card::set_awaiting(waiting.collect());
        let reworked = self.input.nodes.iter().filter(|t| t.reworked);
        card::set_reworked(reworked.map(|t| t.id).collect());
        let tagged = self.input.nodes.iter().filter(|t| !t.new_tags.is_empty());
        card::set_new_tags(tagged.map(|t| (t.id, t.new_tags.clone())).collect());
    }

    /// Routes the links round the cards again when a card has moved: on the ground, for a layer has
    /// its own from the start (`raise`).
    fn route(&mut self) {
        let cards = route_cards(&match self.view {
            View::Tags => self.cards(),
            View::Tasks | View::Areas => self.on_ground(),
        });
        let at: Vec<(u64, i32, i32)> = cards
            .iter()
            .map(|c| (c.id, c.x0 as i32, c.y0 as i32))
            .collect();
        if self.view == View::Areas {
            // the nodes move every frame: curves are cheap, so they are made each time
            let shown = self.drawn_ids();
            let (edges, bridges) = if self.areas.links {
                let (mut edges, causes) = self.links(&shown);
                edges.extend(causes);
                // only a fold hides a task here, and without one there is nothing to look for
                let bridges = match self.levels.hidden().is_empty() {
                    true => Vec::new(),
                    false => model::bridges(&self.input, &shown),
                };
                edges.extend(&bridges);
                (edges, bridges)
            } else {
                (Vec::new(), Vec::new())
            };
            self.wires = route::curved(&cards, &edges);
            route::mark(&mut self.wires, &bridges);
            self.wires_for = None;
        } else if self.wires_for.as_ref() != Some(&at) {
            self.wires = if self.view == View::Tags {
                let edges: Vec<_> = self.tag_view.tags.arrows().collect();
                route::both_ways(&cards, &edges)
            } else {
                self.tree_wires(&cards, &self.drawn_ids())
            };
            self.wires_for = Some(at);
        }
    }

    /// The wires of the links between the tasks `shown`, whose `cards` stand in a tree, and of the bridges:
    /// where one blocks another only through folded tasks.
    fn tree_wires(&self, cards: &[route::Card], shown: &HashSet<u64>) -> Vec<route::Wire> {
        let (mut edges, causes) = self.links(shown);
        // a link to where the task came from may go back to the left, beside the one that blocks
        let x = |id: &u64| cards.iter().find(|c| c.id == *id).map_or(0.0, |c| c.x0);
        let (on, back): (Vec<_>, Vec<_>) = causes.into_iter().partition(|(a, b)| x(a) < x(b));
        edges.extend(on);
        let bridges = model::bridges(&self.input, shown);
        edges.extend(&bridges);
        let mut wires = route::route(cards, &edges);
        route::mark(&mut wires, &bridges);
        wires.append(&mut route::both_ways(cards, &back));
        wires
    }

    /// The tasks drawn on the ground.
    fn drawn_ids(&self) -> HashSet<u64> {
        let hidden = self.levels.hidden();
        let ids = self.built_for.iter().filter(|id| !hidden.contains(id));
        ids.copied().collect()
    }

    /// The links between the tasks `shown`: what blocks what, and what came from what. Of two links
    /// from one task to the same other one the first kind stands.
    #[allow(clippy::type_complexity)]
    fn links(&self, shown: &HashSet<u64>) -> (Vec<(u64, u64)>, Vec<(u64, u64)>) {
        let within = |of: &[(u64, u64)]| -> Vec<(u64, u64)> {
            let drawn = of
                .iter()
                .filter(|(a, b)| shown.contains(a) && shown.contains(b));
            drawn.copied().collect()
        };
        let edges = within(&self.input.edges);
        let mut causes = within(&self.input.causes);
        causes.retain(|c| !edges.contains(c));
        (edges, causes)
    }

    /// The wires that say where a task came from, each with the colour of the type of that task.
    fn cause_colors(&self) -> HashMap<(u64, u64), Color32> {
        let mut out = HashMap::new();
        for (a, b) in &self.input.causes {
            if !self.input.edges.contains(&(*a, *b)) {
                let child = self.input.nodes.iter().find(|t| t.id == *b);
                let color = child.and_then(|t| t.kind.color());
                out.insert((*a, *b), color.unwrap_or(colors().muted));
            }
        }
        out
    }

    /// The shapes under the cards of the top layer: the cards of the ground and its wires, the lower layers,
    /// each over a shade of what is under it, then what is over them all (`air_shapes`). `meta` is the view
    /// the cards of the layer are drawn with.
    fn ground_shapes(
        &self,
        ui: &egui::Ui,
        area: egui::Rect,
        meta: &MetadataFrame,
    ) -> Vec<egui::Shape> {
        let air = self.air(ui.input(|i| i.time));
        let ground = self.ground();
        let lower = self.lifts.split_last().map_or(&[][..], |(_, lower)| lower);
        let mut out = Vec::new();
        for i in 0..=lower.len() {
            // the ground, then the layers
            let own = i.checked_sub(1).map(|i| &lower[i]);
            let graph = own.map_or(&self.graph, |l| &l.graph);
            let at = own.map_or(&ground, |l| &l.at);
            // a card is drawn once, in the highest place it has
            let above =
                |id: &u64| air.contains_key(id) || lower[i..].iter().any(|l| l.at.contains_key(id));
            // the ground of the tab `areas` has nodes, and what lies over it cards
            card::set_nodes(own.is_none() && self.view == View::Areas);
            on_canvas(ui, area, meta, |ctx| {
                let size = match own {
                    Some(_) => card::size().into(),
                    None => self.ground_size(),
                };
                if let Some(l) = own {
                    out.push(shade_of(area, 1.0));
                    let (below, size) = match i.checked_sub(2) {
                        Some(i) => (&lower[i].at, card::size().into()),
                        None => (&ground, self.ground_size()),
                    };
                    let left = l.at.keys().filter_map(|id| below.get(id));
                    out.extend(left.filter_map(|p| cast(ctx, *p, size, 0.0, 0.5, 14.0)));
                    out.extend(frame_of(ctx, &l.at, 1.0));
                }
                for (_, n) in graph.nodes_iter() {
                    let id = n.payload().0;
                    let Some(p) = at.get(&id).filter(|_| !above(&id)) else {
                        continue;
                    };
                    let place = ctx.meta.canvas_to_screen_pos(*p);
                    let place = egui::Rect::from_center_size(
                        place,
                        size * ctx.meta.canvas_to_screen_size(1.0),
                    );
                    if !area.intersects(place) {
                        continue;
                    }
                    if own.is_some() {
                        out.extend(cast(ctx, *p, size, 10.0, 1.0, 26.0));
                        out.push(under(ctx, place, 1.0));
                    }
                    let card = card::Card::from(n.props().clone());
                    out.extend(card.shapes_at(*p, ctx));
                }
            });
            let wires = own.map_or(&self.wires, |l| &l.wires);
            self.wire_shapes(wires, self.rest_lit(), meta, area, &mut out);
        }
        card::set_nodes(self.on_nodes());
        out.append(&mut self.air_shapes(ui, area, meta));
        out
    }

    /// The shapes over the ground and the lower layers: the shade, the marks of the places the lifted cards
    /// left, the frame of the top layer, the cards that go down, and the shadows of the ones of the layer,
    /// which the graph view draws.
    fn air_shapes(
        &self,
        ui: &egui::Ui,
        area: egui::Rect,
        meta: &MetadataFrame,
    ) -> Vec<egui::Shape> {
        let now = ui.input(|i| i.time);
        let (air, below, shade) = (self.air(now), self.rests(), self.shade(now));
        let mut out = vec![shade_of(area, shade)];
        // what is in the air is a card, also on its way down to a node
        card::set_nodes(false);
        let from = match self.lifts.len() {
            0 | 1 => self.ground_size(),
            _ => card::size().into(),
        };
        on_canvas(ui, area, meta, |ctx| {
            for (id, spot) in &air {
                let left = below.get(id);
                out.extend(left.and_then(|at| cast(ctx, *at, from, 0.0, 0.5 * spot.height, 14.0)));
            }
            if let Some(l) = self.lifts.last() {
                out.extend(frame_of(ctx, &l.at, shade));
            }
            let z = ctx.meta.canvas_to_screen_size(1.0);
            let size = egui::Vec2::from(card::size()) * z;
            let up = |id: &u64| self.lifts.last().is_some_and(|l| l.at.contains_key(id));
            // the ones that go down are under the ones of the layer
            let (layer, down): (Vec<_>, Vec<_>) = air.iter().partition(|(id, _)| up(id));
            for (id, spot) in down.into_iter().chain(layer) {
                let place = ctx.meta.canvas_to_screen_pos(spot.at);
                let place = egui::Rect::from_center_size(place, size);
                if !ctx.painter.clip_rect().intersects(place) {
                    continue;
                }
                let there = spot.height * spot.seen;
                let size = card::size().into();
                out.extend(cast(ctx, spot.at, size, 10.0 * spot.height, there, 26.0));
                out.push(under(ctx, place, there));
                if up(id) {
                    continue;
                }
                let mut nodes = self.graph.nodes_iter();
                let own = nodes.find(|(_, n)| n.payload().0 == *id);
                let own = own.map(|(_, n)| card::Card::from(n.props().clone()));
                if let Some(own) = own.or_else(|| self.ghosts.get(id).cloned()) {
                    out.extend(own.shapes_at(spot.at, ctx));
                }
            }
        });
        card::set_nodes(self.on_nodes());
        out
    }

    /// Draws the wires over the graph as the view `meta` has it.
    fn draw_wires(&self, ui: &egui::Ui, area: egui::Rect, meta: &MetadataFrame) {
        let mut painter = ui.painter_at(area);
        let mut shapes = Vec::new();
        let wires = self.lifts.last().map_or(&self.wires, |l| &l.wires);
        self.wire_shapes(wires, self.lit(), meta, area, &mut shapes);
        painter.multiply_opacity(self.wires_seen(ui.input(|i| i.time)));
        painter.extend(shapes);
    }

    /// The shapes of `wires`: the links between the tasks `lit` bright, the others dimmed. In the tab
    /// `tags` the arrows of the selected tag are the bright ones.
    fn wire_shapes(
        &self,
        wires: &[route::Wire],
        lit: Option<HashSet<u64>>,
        meta: &MetadataFrame,
        area: egui::Rect,
        out: &mut Vec<egui::Shape>,
    ) {
        let picked = self.tag(&self.tag_view.selected).map(|n| n.id);
        let tags = self.view == View::Tags;
        let lit = lit.filter(|_| !tags);
        let faded = lit.is_some() || (tags && picked.is_some());
        let bright = |w: &route::Wire| match (tags, picked) {
            (true, Some(id)) => w.from == id || w.to == id,
            _ => lit
                .as_ref()
                .is_none_or(|l| l.contains(&w.from) && l.contains(&w.to)),
        };
        let z = meta.canvas_to_screen_size(1.0);
        let offset = area.left_top().to_vec2();
        if !self.settings.wires {
            return;
        }
        let causes = if tags {
            HashMap::new()
        } else {
            self.cause_colors()
        };
        for w in wires {
            let lit = bright(w);
            let cause = causes.get(&(w.from, w.to)).filter(|_| !w.bridge);
            let plain = if w.bridge {
                colors().muted
            } else {
                colors().wire
            };
            let color = cause.copied().unwrap_or(plain);
            let color = if lit {
                color
            } else {
                color.gamma_multiply(0.16)
            };
            let line: Vec<egui::Pos2> = route::rounded(&w.points, self.settings.corner)
                .into_iter()
                .map(|(x, y)| meta.canvas_to_screen_pos(egui::pos2(x, y)) + offset)
                .collect();
            // the head and the stroke scale with the graph, with no floor
            let s = self.settings.head * z;
            let mut shaft = line.clone();
            let mut head = None;
            if let [.., prev, tip] = line[..] {
                let d = tip - prev;
                if d.length() > 0.0 {
                    let dir = d.normalized();
                    let base = tip - dir * (s * 1.6).min(d.length());
                    let side = egui::vec2(-dir.y, dir.x) * s * 0.7;
                    // the shaft ends where the head starts, not under its narrowing tip
                    if let Some(last) = shaft.last_mut() {
                        *last = base;
                    }
                    head = Some(vec![tip, base + side, base - side]);
                }
            }
            let width = (if lit && faded { 2.0 } else { 1.2 }) * self.settings.stroke * z;
            let stroke = egui::Stroke::new(width, color);
            // a link of a rework is not in `tf.md` yet
            let new = !tags && self.input.new_links.contains(&(w.from, w.to));
            if w.bridge {
                // short dashes far apart: what is between is folded away
                let (dash, gap) = ((4.0 * z).max(2.0), (8.0 * z).max(3.0));
                out.extend(egui::Shape::dashed_line(&shaft, stroke, dash, gap));
            } else if cause.is_some() || new {
                // from far away the dashes keep a size the eye can tell apart
                let (dash, gap) = ((8.0 * z).max(3.0), (5.0 * z).max(2.0));
                out.extend(egui::Shape::dashed_line(&shaft, stroke, dash, gap));
            } else {
                out.push(egui::Shape::line(shaft, stroke));
            }
            if let Some(head) = head {
                out.push(egui::Shape::convex_polygon(head, color, egui::Stroke::NONE));
            }
        }
    }

    /// The collapsed settings of the areas view; a change heats the picture up again.
    fn areas_ui(&mut self, ui: &mut egui::Ui) {
        let old = self.areas.clone();
        let mut restart = false;
        let key = format!("visual areas {}", self.epoch);
        memory::fold(ui, &key, "visual", false, |ui| {
            self.fit_ui(ui);
            let p = &mut self.areas;
            ui.checkbox(&mut p.tag_halos, "tag halos");
            ui.checkbox(&mut p.project_halos, "project halos");
            // a switched off halo or link has no force: its controls are inactive
            ui.add_enabled(
                p.tag_halos || p.project_halos,
                egui::Checkbox::new(&mut self.gradient, "halos fade out at the edges"),
            );
            ui.checkbox(&mut p.links, "dependency links");
            ui.add_enabled(
                p.tag_halos,
                egui::Slider::new(&mut p.tag_pull, 0.0..=3.0).text("pull by a shared tag"),
            );
            ui.add_enabled(
                p.tag_halos,
                egui::Slider::new(&mut p.tag_alien_push, 0.0..=3.0)
                    .text("push aliens out of a tag"),
            );
            ui.add_enabled(
                p.project_halos,
                egui::Slider::new(&mut p.project_pull, 0.0..=3.0).text("pull by a shared project"),
            );
            ui.add_enabled(
                p.project_halos,
                egui::Slider::new(&mut p.project_alien_push, 0.0..=3.0)
                    .text("push aliens out of a project"),
            );
            ui.add_enabled(
                p.links,
                egui::Slider::new(&mut p.link_pull, 0.0..=1.0).text("pull by a link"),
            );
            ui.add(egui::Slider::new(&mut p.repulsion, 0.1..=4.0).text("push apart"));
            ui.add(egui::Slider::new(&mut p.gravity, 0.0..=1.0).text("pull to the centre"));
            ui.add(egui::Slider::new(&mut p.damping, 0.2..=0.95).text("damping"));
            ui.add(egui::Slider::new(&mut p.cooling, 0.002..=0.05).text("cooling"));
            ui.horizontal(|ui| {
                restart = ui.button("restart").clicked();
                if ui.button("defaults").clicked() {
                    *p = areas::Params::default();
                }
            });
        });
        if restart {
            // the force layout starts again from its first picture; the zoom and the pan stay
            self.reset_layout(false);
        }
        if self.areas != old {
            if let Some(sim) = &mut self.sim {
                sim.reheat();
            }
        }
    }

    /// The values of one mode of a search.
    fn pick(&mut self, of: Of, by: By) -> &mut Pick {
        match (of, by) {
            (Of::Tasks, By::Text) => &mut self.filters.text,
            (Of::Tasks, By::Projects) => &mut self.filters.projects,
            (Of::Tasks, By::Tags) => &mut self.filters.tags,
            (Of::Sessions, By::Text) => &mut self.session_text,
            (Of::Sessions, By::Projects) => &mut self.session_projects,
            (Of::Sessions, By::Tags) => &mut self.session_tags,
        }
    }

    /// The names under the input of a search, the closest first, each with the number of its tasks
    /// or sessions; none in the full text.
    fn names(&mut self, of: Of, by: By) -> Vec<(String, usize)> {
        let pick = self.pick(of, by);
        let (chosen, query) = (pick.sel.clone(), pick.query.clone());
        // the next level works with the tasks of the open one
        let data = self.levels.data();
        let nodes = self.input.nodes.iter();
        let nodes = nodes.filter(|t| data.is_none_or(|d| d.contains(&t.id)));
        let (count, tags) = match (of, by) {
            (_, By::Text) => return Vec::new(),
            (Of::Tasks, By::Projects) => (count(nodes.flat_map(|t| &t.projects)), &[][..]),
            (Of::Tasks, By::Tags) => (count(nodes.flat_map(|t| &t.tags)), &self.input.tags[..]),
            (Of::Sessions, By::Projects) => (session_counts(&self.input), &[][..]),
            (Of::Sessions, By::Tags) => (session_tag_counts(&self.input), &self.input.tags[..]),
        };
        let fit = fit(&count, tags, &chosen, &query);
        let first = fit.into_iter().take(NAMES);
        first.map(|(name, n)| (name.to_string(), n)).collect()
    }

    /// Opens a search in the full text, in place of the one that is open.
    fn open_overlay(&mut self, of: Of) {
        self.close_overlay();
        self.overlay = Some(Overlay {
            of,
            by: By::Text,
            at: None,
            fresh: true,
        });
    }

    /// Closes the search. What is typed and not kept as a value goes, so that nothing the page does
    /// not show filters it.
    fn close_overlay(&mut self) {
        if let Some(o) = self.overlay.take() {
            self.pick(o.of, o.by).query.clear();
        }
    }

    /// The search over a bar: its keys and its input. It stands on the top of its bar (`left` the
    /// sessions, `right` the filters), or in that corner of the page while the bar is hidden.
    fn overlay_ui(
        &mut self,
        ctx: &egui::Context,
        left: Option<egui::Rect>,
        right: Option<egui::Rect>,
    ) {
        // a text field that has the keyboard keeps it; ctrl+/ goes from one search to the other
        let slash = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Key {
                    key: egui::Key::Slash,
                    pressed: true,
                    modifiers,
                    ..
                } => Some(*modifiers),
                _ => None,
            })
        });
        let free = !ctx.egui_wants_keyboard_input();
        match slash {
            Some(m) if !m.any() && free => {
                self.open_overlay(Of::Tasks);
                // the slash is not typed in the input
                ctx.input_mut(|i| {
                    i.events
                        .retain(|e| !matches!(e, egui::Event::Text(t) if t == "/"))
                });
            }
            Some(m)
                if m.ctrl
                    && !(m.alt || m.shift || m.mac_cmd)
                    && (free || self.overlay.is_some()) =>
            {
                self.open_overlay(Of::Sessions)
            }
            _ => {}
        }
        let Some(mut o) = self.overlay else { return };
        let key = |k| ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, k));
        if key(egui::Key::Escape) {
            self.close_overlay();
            ctx.request_repaint();
            return;
        }
        if self.pick(o.of, o.by).query.is_empty() && key(egui::Key::Backspace) {
            (o.by, o.at) = (By::Text, None);
        }
        let names = self.names(o.of, o.by);
        if key(egui::Key::ArrowDown) && !names.is_empty() {
            let next = o.at.map_or(0, |at| at + 1);
            o.at = Some(next.min(names.len() - 1));
        }
        if key(egui::Key::ArrowUp) {
            o.at = o.at.and_then(|at| at.checked_sub(1));
        }

        let page = ctx.content_rect();
        let (bar, x) = match o.of {
            Of::Tasks => (right, page.right() - OVERLAY_WIDTH - 8.0),
            Of::Sessions => (left, page.left() + 8.0),
        };
        // with no bar it is under the button that shows the bar
        let hidden = || {
            let at = egui::pos2(x.max(page.left()), page.top() + 36.0);
            egui::Rect::from_min_size(at, egui::vec2(OVERLAY_WIDTH.min(page.width()), 0.0))
        };
        let place = bar.map_or_else(hidden, |bar| bar.shrink(4.0));
        let id = egui::Id::unique(SEARCH_ID);
        // the input has the keyboard as long as it is open
        if !ctx.memory(|m| m.has_focus(id)) {
            ctx.memory_mut(|m| m.request_focus(id));
        }
        let mut taken = None;
        // what the enter would open, of a typed text
        let typing = o.of == Of::Tasks && !self.filters.text.texts().is_empty();
        let found = typing.then(|| found_text(self.filtered().len()));
        let area = egui::Area::new(egui::Id::unique("search-overlay"))
            .fixed_pos(place.left_top())
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                let frame = egui::Frame::popup(ui.style());
                let width = place.width() - frame.total_margin().sum().x;
                // it is a part of the bar it opens over
                let draw = |ui: &mut egui::Ui| {
                    ui.set_width(width);
                    let typed = input_ui(ui, self.pick(o.of, o.by), o, id);
                    if typed.changed() {
                        o.at = None;
                    }
                    let tags = self.input.tags.clone();
                    for by in [By::Text, By::Projects, By::Tags] {
                        pick_ui(ui, self.pick(o.of, by), by, &tags);
                    }
                    if o.by == By::Text {
                        if let Some(found) = &found {
                            let text = format!("enter: {found} · ctrl+enter: apply custom");
                            ui.label(RichText::new(text).small().weak());
                        }
                        return;
                    }
                    ui.horizontal_wrapped(|ui| {
                        for (i, (name, n)) in names.iter().enumerate() {
                            let mut chip = chip(&format!("{name} {n}"), o.by.color(name));
                            if o.at == Some(i) {
                                chip = chip.stroke(egui::Stroke::new(2.0, colors().gold));
                            }
                            if hover(ui.add(chip), &o.by.mean(&tags, name)).clicked() {
                                taken = Some(name.clone());
                            }
                        }
                        if names.is_empty() {
                            ui.weak(format!("no such {}", o.by.name()));
                        }
                    });
                };
                frame.show(ui, |ui| theme::quiet(ui, draw));
            });

        // the input has what was typed in this frame
        let pick = self.pick(o.of, o.by);
        let mut close = false;
        if let Some((by, rest)) = By::typed(&pick.query) {
            let rest = rest.trim_start().to_string();
            pick.query.clear();
            (o.by, o.at) = (by, None);
            self.pick(o.of, by).query = rest;
        }
        if o.of == Of::Tasks && ctrl_enter(ctx) {
            // a typed name is taken as with enter, and everything that is picked is saved
            if o.by != By::Text && !self.pick(o.of, o.by).query.trim().is_empty() {
                let name = self.names(o.of, o.by).into_iter().nth(o.at.unwrap_or(0));
                let pick = self.pick(o.of, o.by);
                pick.sel.extend(name.map(|(name, _)| name));
                pick.query.clear();
            }
            close = self.save_picks(ctx.input(|i| i.time));
        } else if ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
            let empty = self.pick(o.of, o.by).query.trim().is_empty();
            if empty && o.at.is_none() {
                // the tags and the projects that were taken are one level
                close = true;
                if o.of == Of::Tasks {
                    self.confirm(ctx.input(|i| i.time));
                }
            } else if o.by == By::Text && o.of == Of::Tasks {
                // it closes on the level it opened; a text that finds nothing stays to be changed
                close = self.confirm(ctx.input(|i| i.time));
            } else if o.by == By::Text {
                self.pick(o.of, o.by).take_text();
            } else {
                let names = self.names(o.of, o.by);
                let name = names.into_iter().nth(o.at.unwrap_or(0));
                taken = name.map(|(name, _)| name);
            }
        }
        if let Some(name) = taken {
            let pick = self.pick(o.of, o.by);
            pick.sel.insert(name);
            pick.query.clear();
            o.at = None;
        }
        let beside = ctx.input(|i| {
            let at = i.pointer.interact_pos();
            i.pointer.any_click() && at.is_some_and(|p| !area.response.rect.contains(p))
        });
        close |= beside && !o.fresh;
        // the bars, the names and the mode are drawn with it in the next frame
        if close || o.fresh || self.overlay != Some(o) || ctx.input(|i| !i.events.is_empty()) {
            ctx.request_repaint();
        }
        o.fresh = false;
        self.overlay = Some(o);
        if close {
            self.close_overlay();
        }
    }

    /// One frame of the force layout: the cards are read from the graph (a dragged one stays in the
    /// hand), moved by the forces and written back.
    fn step_areas(&mut self, ctx: &egui::Context) {
        if self.view != View::Areas {
            self.fit_settling = false;
            return;
        }
        let cards: Vec<_> = self
            .graph
            .nodes_iter()
            .map(|(i, n)| (i, n.payload().0, n.location(), n.dragged()))
            .collect();
        let drawn: HashSet<u64> = cards.iter().map(|(_, id, _, _)| *id).collect();
        let mut edges = model::order(&self.input);
        edges.retain(|(a, b)| drawn.contains(a) && drawn.contains(b));
        let fresh = self.sim.is_none();
        if fresh {
            let shown = self.shown();
            self.sim = Some(areas::Sim::new(&shown, card::ROOM.0));
        }
        let Some(sim) = self.sim.as_mut() else {
            return;
        };
        let (mut pinned, mut moved) = (HashSet::new(), false);
        for (_, id, at, dragged) in &cards {
            if *dragged {
                pinned.insert(*id);
            }
            if !fresh {
                if let Some(b) = sim.bodies.iter_mut().find(|b| b.id == *id) {
                    moved |= *dragged && b.pos != (at.x, at.y);
                    b.pos = (at.x, at.y);
                }
            }
        }
        // a click only takes the node in the hand: the others stay until it is dragged
        if moved {
            sim.reheat();
        }
        if !sim.at_rest() {
            sim.step(&self.areas, card::ROOM, &edges, &pinned);
        }
        let rest = sim.at_rest();
        let places: Vec<(u64, (f32, f32))> = sim.bodies.iter().map(|b| (b.id, b.pos)).collect();
        for (i, id, _, dragged) in &cards {
            if *dragged {
                continue;
            }
            if let (Some(&(_, p)), Some(n)) = (
                places.iter().find(|(b, _)| b == id),
                self.graph.node_mut(*i),
            ) {
                n.set_location(egui::pos2(p.0, p.1));
            }
        }
        if fresh || !rest {
            ctx.request_repaint();
        }
        if self.fit_settling {
            if self.grab.is_some() {
                self.fit_settling = false;
            } else {
                // the last fit is the one of the cards at rest
                self.fit_once = self.fit_once.max(1);
                self.fit_all = true;
                self.fit_settling = !rest;
            }
        }
    }

    /// Draws the areas under the cards: a soft box round the cards of a project, and over those a
    /// soft box round the cards that carry a tag. The name of a tag is at the top of its box, the
    /// name of a project at the bottom.
    fn draw_areas(&self, ui: &egui::Ui, area: egui::Rect) {
        // with the titles of its nodes
        let (w, h) = card::ROOM;
        let at: std::collections::HashMap<u64, egui::Pos2> = self
            .graph
            .nodes_iter()
            .map(|(_, n)| (n.payload().0, n.location()))
            .collect();
        for kind in [areas::Kind::Project, areas::Kind::Tag] {
            if !self.areas.halo(kind).on {
                continue;
            }
            let mut by_group: BTreeMap<&str, Vec<egui::Pos2>> = BTreeMap::new();
            for t in &self.input.nodes {
                let Some(p) = at.get(&t.id) else { continue };
                let groups = match kind {
                    areas::Kind::Tag => &t.tags,
                    areas::Kind::Project => &t.projects,
                };
                for group in groups {
                    by_group.entry(group).or_default().push(*p);
                }
            }
            for (group, points) in by_group.iter().filter(|(_, p)| p.len() >= 2) {
                let bounds = egui::Rect::from_points(points).expand2(egui::vec2(w, h) / 2.0);
                let (color, name_at) = match kind {
                    areas::Kind::Tag => (theme::tag(group), egui::Align2::LEFT_TOP),
                    areas::Kind::Project => (theme::project(group), egui::Align2::LEFT_BOTTOM),
                };
                self.draw_area(ui, area, bounds, group, color, name_at);
            }
        }
    }

    /// Draws the areas of the projects under the trees of the tree view, each with its name.
    fn draw_project_areas(&self, ui: &egui::Ui, area: egui::Rect) {
        if !self.settings.project_areas {
            return;
        }
        for (project, bounds) in self.project_areas() {
            let color = theme::project(&project);
            self.draw_area(ui, area, bounds, &project, color, egui::Align2::LEFT_TOP);
        }
    }

    /// The project of every area of the tree view and the bounds of its cards, on the canvas.
    fn project_areas(&self) -> Vec<(String, egui::Rect)> {
        let blocks = self.blocks().into_iter().map(|(b, _)| b).collect();
        tree::project_areas(blocks)
            .into_iter()
            .filter(|(project, _)| !project.is_empty())
            .map(|(project, e)| {
                let (x, y) = (e.along, e.across);
                (project, egui::Rect::from_x_y_ranges(x.0..=x.1, y.0..=y.1))
            })
            .collect()
    }

    /// The project of every halo of the areas view and the bounds of its cards, on the canvas.
    fn project_halos(&self) -> Vec<(String, egui::Rect)> {
        let cards = placed_as(&self.graph, card::ROOM.into());
        let mut out: BTreeMap<&String, egui::Rect> = BTreeMap::new();
        for t in &self.input.nodes {
            let Some(card) = cards.get(&t.id) else {
                continue;
            };
            for p in &t.projects {
                let bounds = out.entry(p).or_insert(*card);
                *bounds = bounds.union(*card);
            }
        }
        out.into_iter().map(|(p, r)| (p.clone(), r)).collect()
    }

    /// Draws one area under the cards: a soft box round `bounds` (canvas coordinates) in `color`,
    /// with its name in the corner `name_at`.
    fn draw_area(
        &self,
        ui: &egui::Ui,
        area: egui::Rect,
        bounds: egui::Rect,
        name: &str,
        color: Color32,
        name_at: egui::Align2,
    ) {
        let z = MetadataFrame::new(None).load(ui).canvas_to_screen_size(1.0);
        let painter = ui.painter_at(area);
        let rect = area_on_page(ui, area, bounds);
        let round = egui::CornerRadius::same((24.0 * z).clamp(2.0, 60.0) as u8);
        let fill = color.gamma_multiply(0.15);
        if self.gradient {
            // no border: one box whose edge fades out, so the area is faint at its edge and full
            // inside, and two areas fuse where they meet. One shape and not layers of it: an area
            // often fills the view, and each layer paints all of it again in every frame
            painter
                .add(egui::epaint::RectShape::filled(rect, round, fill).with_blur_width(40.0 * z));
        } else {
            painter.rect_filled(rect, round, fill);
        }
        let shift = if name_at.y() == egui::Align::Max {
            -6.0
        } else {
            6.0
        };
        painter.text(
            name_at.pos_in_rect(&rect) + egui::vec2(12.0, shift) * z,
            name_at,
            name,
            egui::FontId::proportional(16.0 * z),
            color,
        );
    }

    /// The collapsed settings of the view; a change applies at once.
    /// The `fit` box and the `reset` button, the top of both visual sections.
    fn fit_ui(&mut self, ui: &mut egui::Ui) {
        let mut reset = false;
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.fit, "fit")
                .on_hover_text("fit the view whenever a card moves; space fits once");
            reset = ui
                .button("reset")
                .on_hover_text("lay the cards out again and fit the view (key `r`)")
                .clicked();
        });
        if reset {
            self.reset_layout(true);
        }
    }

    fn settings_ui(&mut self, ui: &mut egui::Ui) {
        let old = self.settings.clone();
        let key = format!("visual tree {}", self.epoch);
        memory::fold(ui, &key, "visual", false, |ui| {
            self.fit_ui(ui);
            let s = &mut self.settings;
            ui.add(egui::Slider::new(&mut s.level_gap, 20.0..=400.0).text("gap between levels"));
            ui.add(egui::Slider::new(&mut s.row_gap, 0.0..=200.0).text("gap in a level"));
            ui.add(egui::Slider::new(&mut s.card_w, 120.0..=480.0).text("card width"));
            ui.add(egui::Slider::new(&mut s.card_h, 50.0..=200.0).text("card height"));
            ui.add(egui::Slider::new(&mut s.title_chars, 10..=160).text("title length"));
            ui.checkbox(&mut s.wires, "links");
            ui.checkbox(&mut s.project_areas, "project areas");
            ui.add(egui::Slider::new(&mut s.corner, 0.0..=40.0).text("link corner"));
            ui.add(egui::Slider::new(&mut s.stroke, 0.3..=4.0).text("link width"));
            ui.add(egui::Slider::new(&mut s.head, 2.0..=24.0).text("arrowhead"));
            if ui.button("defaults").clicked() {
                *s = Settings::default();
            }
        });
        if self.settings != old {
            card::set_size(self.settings.card_w, self.settings.card_h);
            self.wires_for = None;
            if self.settings.relayouts(&old) {
                // the geometry of the tree changed: its cards are laid out again, the zoom and the
                // pan stay
                self.reset_layout(false);
            }
        }
    }

    /// The left bar: the running sessions (a pulsing mark, its title, its tasks in the order of the
    /// plan with their status and how long ago the agent spoke; a silent one is never removed by a
    /// timer), then the queued ones by project, for each has a queue of its own, then the other
    /// ended ones by how far they came (`model::Block`), the history last.
    fn sessions_ui(&mut self, ui: &mut egui::Ui) {
        let muted = colors().muted;
        ui.add_space(6.0);
        if self.input.all_sessions().next().is_none() {
            ui.label(
                RichText::new(
                    "no session yet: the agent waits for a play, or hands its plan over with `tf session start`",
                )
                .small()
                .color(muted),
            );
            return;
        }
        let picks = [
            (By::Text, &mut self.session_text),
            (By::Projects, &mut self.session_projects),
            (By::Tags, &mut self.session_tags),
        ];
        let open = search_ui(ui, "ctrl+/");
        for (by, pick) in picks {
            pick_ui(ui, pick, by, &self.input.tags);
        }
        if open {
            self.open_overlay(Of::Sessions);
        }
        let [running, planned, history] = self.visible_sessions();
        let mut ended = [planned, history].concat();
        // what ended last is first
        ended.sort_by_key(|s| std::cmp::Reverse(s.ended));
        if running.is_empty() && ended.is_empty() {
            ui.add_space(4.0);
            ui.label(RichText::new("no session matches").small().color(muted));
            return;
        }
        let mut select = None;
        let mut whole = None;
        if !running.is_empty() {
            // the dot breathes while a session runs, so the bar needs frames
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(250));
            section_name(ui, "running", running.len());
            for s in running {
                self.session_block(ui, s, &mut select, &mut whole);
            }
        }
        // a plan whose tasks went on in a later session is history, also when it is still in the queue
        let (queued, ended): (Vec<_>, Vec<_>) = ended.into_iter().partition(|s| Self::in_queue(s));
        Self::drag_scroll(ui);
        if !queued.is_empty() {
            ui.add_space(10.0);
            section_name(ui, "queued", queued.len());
        }
        let mut queues: BTreeMap<&str, Vec<&model::Session>> = BTreeMap::new();
        for s in queued {
            queues.entry(&s.root).or_default().push(s);
        }
        for (root, mut queue) in queues {
            queue.sort_by_key(|s| s.queued.as_ref().map(|q| q.at));
            ui.add_space(4.0);
            ui.label(RichText::new(root).small().monospace().color(muted));
            for s in queue {
                self.session_block(ui, s, &mut select, &mut whole);
            }
        }
        for block in model::Block::ALL {
            let sessions: Vec<_> = ended.iter().filter(|s| s.block == block).collect();
            if sessions.is_empty() {
                continue;
            }
            ui.add_space(10.0);
            section_name(ui, block.name(), sessions.len());
            for s in sessions {
                self.session_block(ui, s, &mut select, &mut whole);
            }
        }
        // a click on a task of a session focuses it, a click elsewhere on its card all of them
        let now = ui.input(|i| i.time);
        if let Some(id) = select {
            self.focus_on(id, now);
        } else if let Some(id) = whole {
            self.focus_session(id, now);
        }
    }

    /// The running sessions, the saved plans and the history that match the search of the bar:
    /// the texts, the chosen projects and the chosen tags.
    fn visible_sessions(&self) -> [Vec<&model::Session>; 3] {
        fn pick<'a>(app: &App, all: &'a [model::Session]) -> Vec<&'a model::Session> {
            let texts = app.session_text.texts();
            let projects = app.session_projects.names();
            let tags = app.session_tags.names();
            let tagged = |s: &model::Session| {
                if tags.is_empty() {
                    return true;
                }
                let has = model::session_tags(&app.input, s);
                tags.pass(|t| has.contains(t.as_str()))
            };
            all.iter()
                .filter(|s| model::session_matches(&app.input, s, &texts))
                .filter(|s| projects.pass(|p| *p == s.root))
                .filter(|s| tagged(s))
                .collect()
        }
        [
            &self.input.sessions,
            &self.input.planned,
            &self.input.history,
        ]
        .map(|all| pick(self, all))
    }

    /// The card of a session. The card itself is under what is on it: a click on a task of it or on
    /// a button is theirs (`select`), any other click takes the whole session (`whole`), and a
    /// hover that is on no task is a hover of the session. One in a queue is dragged to another place of it.
    fn session_block(
        &self,
        ui: &mut egui::Ui,
        s: &model::Session,
        select: &mut Option<u64>,
        whole: &mut Option<u64>,
    ) {
        let queued = Self::in_queue(s);
        let sense = match queued {
            true => egui::Sense::click_and_drag(),
            false => egui::Sense::click(),
        };
        let card = egui::UiBuilder::new()
            .id_salt(("session card", s.id))
            .sense(sense);
        let block = ui.scope_builder(card, |ui| {
            // a text that can be selected would take the click of the card
            ui.style_mut().interaction.selectable_labels = false;
            let card = ui.response();
            if queued {
                card.dnd_set_drag_payload(Dragged(s.id));
            }
            if egui::DragAndDrop::payload::<Dragged>(ui.ctx()).is_some_and(|d| d.0 == s.id) {
                ui.multiply_opacity(0.4);
            }
            let link = self.link_preview.get();
            self.session_card(ui, s, select);
            if card.contains_pointer() && self.link_preview.get() == link {
                self.session_hover.set(Some(s.id));
            }
            if card.clicked() {
                *whole = Some(s.id);
            }
        });
        if queued {
            self.drop_ui(ui, s, block.response.rect);
        }
    }

    /// Whether the session stands in the section `queued`.
    fn in_queue(s: &model::Session) -> bool {
        s.block == model::Block::Planned && s.queued.is_some()
    }

    /// The card of the queued session `s`, drawn in `rect`, as the place for one that is dragged: over its upper half
    /// that one goes before it, over the lower half after it, and a line shows where. The server moves it, and the
    /// next graph has the order. A card of another project is no place, and neither is where the dragged one stands.
    fn drop_ui(&self, ui: &egui::Ui, s: &model::Session, rect: egui::Rect) {
        let Some(dragged) = egui::DragAndDrop::payload::<Dragged>(ui.ctx()) else {
            return;
        };
        let Some(pos) = ui.input(|i| i.pointer.latest_pos()) else {
            return;
        };
        let gap = ui.spacing().item_spacing.y;
        let over = rect.expand2(egui::vec2(0.0, gap / 2.0));
        if !over.contains(pos) || !ui.clip_rect().contains(pos) {
            return;
        }
        let of = self.input.planned.iter().find(|d| d.id == dragged.0);
        let of = of.filter(|d| Self::in_queue(d) && d.root == s.root);
        let at = |s: &model::Session| s.queued.as_ref().map_or(0, |q| q.at);
        let Some(from) = of.map(at) else { return };
        let after = pos.y > rect.center().y;
        let next = if after { at(s) + 1 } else { at(s) };
        if next == from || next == from + 1 {
            return;
        }
        // the line after a card is the one before the next card
        let y = if after {
            rect.bottom() + gap
        } else {
            rect.top()
        } + 1.0;
        let line = egui::Stroke::new(3.0, colors().text);
        ui.painter().hline(rect.x_range(), y, line);
        if ui.input(|i| i.pointer.any_released()) {
            egui::DragAndDrop::clear_payload(ui.ctx());
            let side = if after { "after" } else { "before" };
            Self::say(dragged.0, "move", format!("{side} {}", s.id));
        }
    }

    /// While a card is dragged near the upper or the lower end of the bar, the list goes on that way.
    fn drag_scroll(ui: &egui::Ui) {
        const NEAR: f32 = 48.0;
        const SPEED: f32 = 700.0;
        if !egui::DragAndDrop::has_payload_of_type::<Dragged>(ui.ctx()) {
            return;
        }
        let Some(pos) = ui.input(|i| i.pointer.latest_pos()) else {
            return;
        };
        let room = ui.clip_rect();
        if !room.x_range().contains(pos.x) {
            return;
        }
        let up = (room.top() + NEAR - pos.y).clamp(0.0, NEAR);
        let down = (pos.y - room.bottom() + NEAR).clamp(0.0, NEAR);
        if up == down {
            return;
        }
        let by = (up - down) / NEAR * SPEED * ui.input(|i| i.stable_dt.min(0.1));
        let at_once = egui::style::ScrollAnimation::none();
        ui.scroll_with_delta_animation(egui::vec2(0.0, by), at_once);
        ui.ctx().request_repaint();
    }

    fn session_card(&self, ui: &mut egui::Ui, s: &model::Session, select: &mut Option<u64>) {
        let muted = colors().muted;
        let running = s.ended.is_none();
        ui.add_space(4.0);
        // a plan that waits for the owner is seen at a glance: its block has the frame of its state
        let ready = running
            && s.agent
                .as_ref()
                .is_some_and(|a| a.state == model::AgentState::Ready)
            || s.approve
            || s.next == Some(model::Next::Groom)
            || model::end_question(&self.input, s.id)
                .is_some_and(|q| q.awaits == model::Awaits::Page);
        let mut frame = egui::Frame::group(ui.style());
        if ready {
            frame = frame.stroke(egui::Stroke::new(1.5, model::AgentState::Ready.color()));
        }
        // the focus is over any other border, and its fill tells it from a plan that waits
        if self.focused_session().is_some_and(|f| std::ptr::eq(f, s)) {
            frame = frame.fill(colors().paper_hot);
            frame = frame.stroke(egui::Stroke::new(2.0, colors().text));
            // a pixel wider than the plain one: the margin gives it back, so no text moves
            frame.inner_margin -= 1;
        }
        frame.show(ui, |ui| {
            self.title_ui(ui, s);
            if !s.root.is_empty() {
                ui.label(RichText::new(&s.root).small().monospace().color(muted));
            }
            // what the owner clicks stands over all that comes and grows
            self.next_ui(ui, s, "card", None);
            self.include_ui(ui, s);
            if let Some(started) = &s.agent {
                self.started_ui(ui, started);
            }
            Self::model_ui(ui, s);
            progress::short(ui, &progress::of_session(s, now_secs()));
            self.session_id_ui(ui, &s.claude, &s.resume);
            self.commits_ui(ui, &s.commits);
            if s.stats.is_some() || !s.service.is_empty() {
                let all = model::sum(s.stats.iter().flatten().flatten().chain(&s.service));
                let tokens = model::short_count(all.tokens());
                let (time, cost) = (model::short_time(all.secs), model::short_cost(all));
                let text = format!("{time} · {tokens} tokens · {cost}");
                let line = ui.label(RichText::new(text).small().color(muted));
                line.on_hover_text(COST_HINT);
            }
            if running && s.groomings.is_empty() {
                self.plan_ui(ui, s.id, select);
            }
            self.bare_ui(ui, s);
            for st in &s.tasks {
                let task = self.input.nodes.iter().find(|t| t.id == st.id);
                let (mark, color, dropped) = task_mark(task.map(|t| t.state), st.status);
                let name = task.map_or(String::new(), |t| t.title.clone());
                // the browser draws the character of a check as an emoji, which has a colour of its own
                let word = mark.strip_prefix("✔ ");
                let mark = Word {
                    check: word.is_some(),
                    text: RichText::new(word.unwrap_or(mark)).color(color),
                };
                let mut text = RichText::new(format!("{}  {name}", st.id));
                if dropped {
                    text = text.strikethrough();
                }
                // no hover text here: it would open over the next task and take its click, which the card of the
                // link does not
                if self.task_link(ui, Some(mark), text, st.id, true).clicked() {
                    *select = Some(st.id);
                }
            }
        });
    }

    /// What the owner does next with the session, in one way wherever it is drawn: on its card, in its view and in
    /// the view of the task `task` of it. More than one of them may be on the screen, so `place` is in the ids.
    fn next_ui(&self, ui: &mut egui::Ui, s: &model::Session, place: &str, task: Option<u64>) {
        if s.ended.is_none() {
            // the view of a session asks it over everything else
            if place != "summary" {
                self.end_ui(ui, s.id, place);
            }
            self.approve_ui(ui, s, place);
            let mine = |g: &&model::Grooming| task.is_none_or(|id| id == g.id);
            for (i, g) in s.groomings.iter().filter(mine).enumerate() {
                if place == "card" {
                    self.groom_line(ui, s, g);
                    continue;
                }
                if i > 0 {
                    ui.separator();
                }
                self.groom_ui(ui, s, g, place);
            }
        }
        self.failed_ui(ui, s, place);
        self.saved_ui(ui, s, place);
        // the view of a task has the button at its top; `restart` plans the tasks of a failed session
        if s.next == Some(model::Next::Plan) && task.is_none() && s.left.is_none() {
            let open = model::open_tasks(&self.input, s.id);
            ui.push_id(("play", place), |ui| self.play_button(ui, &open));
        }
        // the ui says which session the page may end
        let hint =
            "put this session into the history: its open tasks are free, and it has no next step. The \
                    id of its conversation still resumes it";
        if s.ends && ui.small_button("end").on_hover_text(hint).clicked() {
            END.with(|e| e.set(Some(s.id)));
        }
    }

    /// The two ways on with a session whose agent failed: its conversation goes on, or a fresh agent begins its
    /// work again. Under them stands what the agent left in the repositories, and why the ui refused.
    fn failed_ui(&self, ui: &mut egui::Ui, s: &model::Session, place: &str) {
        let Some(left) = &s.left else { return };
        ui.add_space(4.0);
        let mut restart = false;
        let planned = s.saved.as_ref().is_some_and(|p| p.changed.is_empty());
        let fits = s.saved.is_none() || planned;
        ui.push_id(("failed", place), |ui| {
            ui.horizontal_wrapped(|ui| {
                let hint = "the agent goes on where it failed, in this session and with its own model: it remembers \
                            all that was said";
                let may = s.takes && s.held.is_empty();
                let on = ui.add_enabled(may, egui::Button::new("continue"));
                let why = match s.held.is_empty() {
                    true => &s.busy,
                    false => &s.held,
                };
                if on.on_hover_text(hint).on_disabled_hover_text(why).clicked() {
                    Self::say(s.id, "continue", String::new());
                }
                let hint = match planned {
                    true => "a fresh agent implements the approved plan in a new session: it is told what is left",
                    false => "a fresh agent plans the open tasks again in a new session",
                };
                let may = fits && s.held.is_empty();
                let again = ui.add_enabled(may, egui::Button::new("restart"));
                let why = match fits {
                    true => &s.held,
                    false => "its tasks were changed since: plan it again",
                };
                let again = again.on_hover_text(hint).on_disabled_hover_text(why);
                restart = again.clicked();
            });
        });
        let model = self.models_ui(ui, ("restart", s.id), None, s.advice.as_ref());
        if restart {
            Self::say(s.id, "restart", model);
        }
        self.advice_ui(ui, s.advice.as_ref(), false, "");
        self.held_ui(ui, s);
        for line in left {
            let text = RichText::new(format!("left in {line}")).small();
            ui.add(egui::Label::new(text.color(colors().muted)).wrap());
        }
        if s.saved.is_none() {
            self.refused_ui(ui, s);
        }
    }

    /// Why the ui did not start an agent for the session at the last click; mostly nothing.
    fn refused_ui(&self, ui: &mut egui::Ui, s: &model::Session) {
        let refused = self.start_refused.as_ref().filter(|r| r.0 == s.id);
        let why = refused.map_or(&s.refused, |r| &r.1);
        if !why.is_empty() {
            self.line(ui, why, |t| t.small().color(colors().warn));
        }
    }

    /// Whether the next agent goes on in the conversation of the session or is a fresh one: a click picks, and
    /// the pick stays for this choice. `first` is what is picked before. True for the conversation.
    fn way_ui(ui: &mut egui::Ui, s: &model::Session, first: bool) -> bool {
        let id = Self::way_id(s);
        let mut pick = ui.data(|d| d.get_temp::<bool>(id));
        let on = pick.unwrap_or(first);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("agent").small().color(colors().muted));
            let hint = "a new session with a conversation of its own: the agent reads the plan or the tasks and \
                        nothing else, which costs least";
            let fresh = theme::choice(ui, !on, "fresh");
            if fresh.on_hover_text(hint).clicked() {
                pick = Some(false);
            }
            let name = match Self::size_of(s) {
                Some(size) => format!("goes on in its conversation ({size})"),
                None => "goes on in its conversation".into(),
            };
            let hint = "the same session goes on: the agent remembers all that was said, and reads all of it again";
            if theme::choice(ui, on, name).on_hover_text(hint).clicked() {
                pick = Some(true);
            }
        });
        if let Some(pick) = pick {
            ui.data_mut(|d| d.insert_temp(id, pick));
        }
        pick.unwrap_or(first)
    }

    fn way_id(s: &model::Session) -> egui::Id {
        egui::Id::unique(("way", s.id))
    }

    /// The first row of a session: the indicator of its state, which the hover names, its title and its
    /// age; then what it is about. (`model::session_name`)
    fn title_ui(&self, ui: &mut egui::Ui, s: &model::Session) {
        let muted = colors().muted;
        let running = s.ended.is_none();
        let title = model::session_name(&self.input, s);
        ui.horizontal_wrapped(|ui| {
            let size = egui::vec2(10.0, 10.0);
            let (r, dot) = ui.allocate_exact_size(size, egui::Sense::hover());
            let (name, color, radius) = if s.left.is_some() {
                ("session failed", colors().fail, 4.0)
            } else if s.saved.is_some() && !running {
                ("plan saved", model::State::Planned.color(), 3.0)
            } else if running {
                let wave = (ui.input(|i| i.time) * 3.0).sin() as f32 * 0.5 + 0.5;
                let color = colors().green.gamma_multiply(0.55 + 0.45 * wave);
                ("session running", color, 4.0)
            } else {
                ("session ended", muted, 3.0)
            };
            ui.painter().circle_filled(r.center(), radius, color);
            dot.on_hover_text(name);
            ui.label(theme::heavy(ui, title));
            let since = ago(now_secs().saturating_sub(s.ended.unwrap_or(s.at)));
            let since = RichText::new(format!("{since} ago")).small();
            ui.label(since.color(muted));
            if !s.tasks.is_empty() {
                let number = RichText::new(format!("#{}", s.id)).small().color(muted);
                let hint = "the number of the session, for `tf -p` and `tf session`";
                ui.label(number).on_hover_text(hint);
            }
        });
        if !s.summary.is_empty() {
            self.line(ui, &s.summary, |t| t.small().color(muted));
        }
    }

    /// What to expect of a session with no task yet.
    fn bare_ui(&self, ui: &mut egui::Ui, s: &model::Session) {
        if s.tasks.is_empty() && s.ended.is_none() {
            let text = "what it proposes and asks shows here";
            ui.label(RichText::new(text).small().color(colors().muted));
        }
    }

    /// The model that works a session in a terminal; an agent of the ui names its own.
    fn model_ui(ui: &mut egui::Ui, s: &model::Session) {
        let own = s.agent.as_ref();
        let own = own.is_some_and(|a| a.state != model::AgentState::Resumed);
        if !own && !s.model.is_empty() {
            ui.label(RichText::new(&s.model).color(colors().muted));
        }
    }

    /// How far a session or a task is, as a list. Returns the task or the session a click focuses.
    fn progress_ui(&self, ui: &mut egui::Ui, lines: &[progress::Line]) -> Option<progress::Click> {
        if lines.is_empty() {
            return None;
        }
        ui.add_space(4.0);
        let link = |ui: &mut egui::Ui, text, id| self.task_link(ui, None, text, id, false);
        let click = progress::list(ui, lines, &link);
        ui.add_space(4.0);
        click
    }

    /// Sends what the owner did to the plan of the session `session` to the server.
    fn say(session: u64, what: &'static str, body: String) {
        PLAN.with(|p| p.borrow_mut().push((session, what, body)));
    }

    /// `answer in terminal`: the hooks of the session wait no more, and Claude Code asks there. An
    /// agent in the background has no terminal: it ends, and its session goes on in one.
    fn terminal_button(&self, ui: &mut egui::Ui, session: u64) {
        let of = self.input.sessions.iter().find(|s| s.id == session);
        // a grooming has no agent
        if of.is_some_and(|s| !s.groomings.is_empty()) {
            return;
        }
        let agent = of.and_then(|s| s.agent.as_ref());
        let (name, hint) = if agent.is_some_and(|a| a.state.runs()) {
            (
                "continue in terminal",
                "the agent in the background ends: a click on the id of its session copies the \
                 line that resumes it in a terminal",
            )
        } else {
            (
                "answer in terminal",
                "stop waiting here: Claude Code asks in its terminal, as without tf",
            )
        };
        let b = ui.small_button(name).on_hover_text(hint);
        if b.clicked() {
            Self::say(session, "terminal", String::new());
        }
    }

    /// The approval of a plan that waits for it: `start implementation`, or `keep planning` with
    /// what the owner wants changed.
    fn approve_ui(&self, ui: &mut egui::Ui, s: &model::Session, place: &str) {
        if !s.approve {
            let stopped = |a: &model::Started| a.state == model::AgentState::Stopped;
            if s.mode == Some(model::Mode::Ready) && !s.agent.as_ref().is_some_and(stopped) {
                let text = "the plan is approved in the terminal";
                ui.label(RichText::new(text).small());
            }
            return;
        }
        ui.add_space(4.0);
        let plan = self.input.plans.iter().find(|p| p.session == s.id);
        let proposes = plan.is_some_and(|p| p.proposals.iter().any(|x| !x.declined));
        // another agent gets the plan by its tasks: with none only this one may go on
        let runs = s.agent.as_ref().filter(|a| a.state.runs());
        let own = runs.is_none().then_some("this terminal");
        // a plan with no task has nothing to be kept for
        let keeps = proposes || !s.tasks.is_empty();
        let (mut queue, mut save) = (false, false);
        let id = egui::Id::unique(("keep planning", place, s.id));
        let (text, _) = kept_input(ui, id, "what to change", "");
        // with something to send the way on is the agent, else the plan is good as it is
        let sends = !text.trim().is_empty();
        // the buttons are over what comes later or gets longer. The row wraps in a narrow bar
        let row = ui.horizontal_wrapped(|ui| {
            let ready = model::Mode::Ready.color();
            let start = |ui: &mut egui::Ui| {
                let b = way_on("▶ start implementation", !sends, ready);
                ui.add_enabled(s.held.is_empty(), b)
            };
            let keep = |ui: &mut egui::Ui| {
                let hint = "do not approve: the agent goes on planning, with your words";
                let b = ui.add(way_on("keep planning", sends, ready));
                if b.on_hover_text(hint).clicked() {
                    Self::say(s.id, "keep", text.trim().to_string());
                    ui.data_mut(|d| d.remove_temp::<String>(id));
                }
            };
            let start = if sends {
                keep(ui);
                start(ui)
            } else {
                let start = start(ui);
                keep(ui);
                start
            };
            if keeps {
                queue = Self::queue_button(ui, s);
                let text = RichText::new("save as plan").color(model::State::Planned.color());
                let hint = "approve the plan for later: its tasks are written to tf.md now, the \
                            agent ends its turn, and the plan waits in `planned` for its start";
                save = ui.button(text).on_hover_text(hint).clicked();
            }
            self.terminal_button(ui, s.id);
            start
        });
        let model = match keeps {
            true => self.models_ui(ui, ("start", s.id), own, s.advice.as_ref()),
            false => String::new(),
        };
        let name = self.input.models.iter().find(|m| m.id == model);
        let same = name.is_none_or(|m| runs.is_some_and(|a| a.model == m.name));
        // the conversation of a terminal is open: only the terminal itself goes on in it
        let on = match runs {
            Some(_) if !model.is_empty() => Self::way_ui(ui, s, same),
            _ => same,
        };
        let hint = match (same, on) {
            (true, true) => "approve the plan: the agent leaves plan mode and starts the work",
            (false, true) => {
                "approve the plan: it is saved, and this model goes on in the conversation and implements it"
            }
            _ => "approve the plan: it is saved, and a new agent implements it in a session of its own",
        };
        let how = match (runs.is_some() && !model.is_empty(), on) {
            (false, _) => model,
            (_, true) => format!("{model} on"),
            (_, false) => format!("{model} fresh"),
        };
        let hint = match sends {
            true => format!("{hint}. What you typed in `what to change` is not used"),
            false => hint.to_string(),
        };
        if row.inner.on_hover_text(hint).clicked() {
            Self::say(s.id, "start", how);
        } else if queue {
            Self::say(s.id, "queue", how);
        } else if save {
            Self::say(s.id, "save", String::new());
        }
        if keeps {
            self.advice_ui(ui, s.advice.as_ref(), s.looks, "looking at the plan...");
        }
        self.held_ui(ui, s);
        ui.add_space(4.0);
    }

    /// The button that puts the plan into the queue of its project. True when it is clicked.
    fn queue_button(ui: &mut egui::Ui, s: &model::Session) -> bool {
        let text = match s.turn {
            turn if turn > 0 && !s.full => format!("queue as #{turn}"),
            _ => "queue".to_string(),
        };
        let text = RichText::new(text).color(model::State::Planned.color());
        let hint = "approve the plan, and start it in its turn: its tasks are written to tf.md now, and the ui \
                    starts it by itself, with this model and agent, when the implementations before it in this \
                    project are over";
        let full = "the queue of the project is full: implement it now, or save it";
        let no = if s.unfit.is_empty() { full } else { &s.unfit };
        let button = ui.add_enabled(!s.full && s.unfit.is_empty(), egui::Button::new(text));
        button
            .on_hover_text(hint)
            .on_disabled_hover_text(no)
            .clicked()
    }

    /// A saved plan in the queue: its place, how it starts and what it waits for. Returns how it starts, for a
    /// start at once.
    fn queued_ui(&self, ui: &mut egui::Ui, q: &model::Queued) -> String {
        let agent = match q.on {
            true => "goes on in its conversation",
            false => "a fresh agent",
        };
        let text = format!("queued {} of {} · {} · {agent}", q.at, q.of, q.model);
        let hint = "drag its card in the section `queued` to change the order";
        ui.label(RichText::new(text).color(model::State::Planned.color()))
            .on_hover_text(hint);
        if !q.waits.is_empty() {
            self.line(ui, &q.waits, |t| t.small().color(colors().muted));
        }
        self.queued_how(q)
    }

    /// The model and the way of a queued plan, as the ui reads them.
    fn queued_how(&self, q: &model::Queued) -> String {
        let model = self.input.models.iter().find(|m| m.name == q.model);
        let model = model.map_or("", |m| &m.id);
        let how = if q.on { "on" } else { "fresh" };
        format!("{model} {how}").trim().to_string()
    }

    /// The model and the way that are picked for the saved plan of the session, on its card or in the queue.
    fn picked_how(&self, ui: &egui::Ui, s: &model::Session) -> String {
        if let Some(q) = &s.queued {
            return self.queued_how(q);
        }
        let model = ui.data(|d| d.get_temp::<String>(Self::model_id(("start", s.id))));
        let first = || self.input.models.first().map(|m| m.id.clone());
        let model = model.filter(|m| !m.is_empty()).or_else(first);
        let on = ui.data(|d| d.get_temp::<bool>(Self::way_id(s)));
        let how = if s.takes && on == Some(true) {
            "on"
        } else {
            "fresh"
        };
        format!("{} {how}", model.unwrap_or_default())
            .trim()
            .to_string()
    }

    /// The button that adds the picked tasks to what the session plans or grooms, while the ui says that it may
    /// (`Session::adds`). An agent that plans has to think again, so the owner confirms that; other picks ask anew.
    fn include_ui(&self, ui: &mut egui::Ui, s: &model::Session) {
        let Some(adds) = s.adds else { return };
        let (new, not) = model::joins(&self.input, s, self.picks());
        // the question is about these picks: with others, or none, it is closed
        let id = egui::Id::unique(("include", s.id));
        let asked = ui.data(|d| d.get_temp::<Vec<u64>>(id));
        let asked = asked.is_some_and(|of| !new.is_empty() && of == new);
        if !asked {
            ui.data_mut(|d| d.remove_temp::<Vec<u64>>(id));
        }
        if new.is_empty() && not.is_empty() {
            return;
        }
        let to = match adds {
            model::Adds::Groom => "add to grooming".to_string(),
            _ if new.len() > 1 => format!("add {} tasks to plan", new.len()),
            _ => "add to plan".to_string(),
        };
        let hint = match adds {
            model::Adds::Groom => "each task is groomed by itself, beside the others",
            _ if s.ended.is_some() => {
                "the saved plan is dropped, and an agent plans its open tasks and the new ones"
            }
            _ => "the agent plans again, with the new tasks",
        };
        let mut add = false;
        ui.push_id(id, |ui| {
            if adds == model::Adds::Warn && asked {
                let text = "the agent has to reset its progress and think again with the new tasks";
                self.line(ui, text, |t| t.color(colors().orange));
                ui.horizontal_wrapped(|ui| {
                    add = ui.button("add and plan again").clicked();
                    if add || ui.button("cancel").clicked() {
                        ui.data_mut(|d| d.remove_temp::<Vec<u64>>(id));
                    }
                });
                return;
            }
            let why = not.join("\n");
            let hint = format!("{hint}\n{why}");
            let button = ui.add_enabled(!new.is_empty(), egui::Button::new(to));
            let button = button.on_hover_text(hint.trim_end());
            if button.on_disabled_hover_text(why).clicked() {
                match adds {
                    model::Adds::Warn => drop(ui.data_mut(|d| d.insert_temp(id, new.clone()))),
                    _ => add = true,
                }
            }
        });
        if add {
            let ids: Vec<String> = new.iter().map(u64::to_string).collect();
            let mut body = ids.join(" ");
            if s.saved.is_some() {
                body = format!("{body}\n{}", self.picked_how(ui, s));
            }
            Self::say(s.id, "include", body);
        }
        // the controls of a saved plan have it already
        if s.saved.is_none() {
            self.refused_ui(ui, s);
        }
    }

    /// Why the plan cannot start now, beside the implementations that run.
    fn held_ui(&self, ui: &mut egui::Ui, s: &model::Session) {
        if !s.held.is_empty() {
            self.line(ui, &s.held, |t| t.color(colors().orange));
        }
    }

    /// What the owner does with a saved plan.
    fn saved_ui(&self, ui: &mut egui::Ui, s: &model::Session, place: &str) {
        let Some(saved) = &s.saved else { return };
        if s.ended.is_some() && s.block == model::Block::History {
            let text = "a later session has the tasks of this plan: it cannot start";
            let text = RichText::new(text).small().color(colors().muted);
            ui.add(egui::Label::new(text).wrap());
            return;
        }
        ui.add_space(4.0);
        // the start of a failed one is `failed_ui`
        let failed = s.left.is_some();
        let (mut start, mut queue) = (false, false);
        ui.push_id(place, |ui| {
            ui.horizontal_wrapped(|ui| {
                if !failed {
                    let text = RichText::new("▶ start implementation").color(colors().ink);
                    let button = egui::Button::new(text.strong()).fill(model::Mode::Ready.color());
                    let hint =
                        "the ui starts an agent on this plan: it implements it with no planning";
                    let may = saved.changed.is_empty() && s.held.is_empty();
                    let button = ui.add_enabled(may, button);
                    start = button.on_hover_text(hint).clicked();
                    if s.queued.is_some() {
                        let hint = "the plan stays saved, and starts only when you start it";
                        let leave = ui.button("leave the queue");
                        if leave.on_hover_text(hint).clicked() {
                            Self::say(s.id, "dequeue", String::new());
                        }
                    } else if saved.changed.is_empty() {
                        queue = Self::queue_button(ui, s);
                    }
                }
                let hint = "forget this plan and plan the open tasks of the session again";
                if ui.small_button("plan again").on_hover_text(hint).clicked() {
                    Self::say(s.id, "again", String::new());
                }
                let hint = "forget this plan and put the session into the history: its tasks \
                     stay in tf.md, open and free";
                if ui.small_button("discard").on_hover_text(hint).clicked() {
                    Self::say(s.id, "discard", String::new());
                }
            });
        });
        let mut how = String::new();
        if let Some(q) = &s.queued {
            how = self.queued_ui(ui, q);
        } else if !failed {
            let model = self.models_ui(ui, ("start", s.id), None, s.advice.as_ref());
            let on = s.takes && Self::way_ui(ui, s, false);
            let on = if on { "on" } else { "fresh" };
            how = format!("{model} {on}").trim().to_string();
            self.advice_ui(ui, s.advice.as_ref(), s.looks, "looking at the plan...");
            self.held_ui(ui, s);
        }
        if start {
            Self::say(s.id, "implement", how);
        } else if queue {
            Self::say(s.id, "enqueue", how);
        }
        if !saved.changed.is_empty() {
            let ids: Vec<String> = saved.changed.iter().map(u64::to_string).collect();
            let text = format!(
                "outdated: changed since the plan was saved: {}. Plan it again",
                ids.join(", ")
            );
            self.line(ui, &text, |t| t.color(colors().orange));
        }
        self.refused_ui(ui, s);
        ui.add_space(4.0);
    }

    /// `142.0k tokens`: how long the conversation of the session is, when it is known.
    fn size_of(s: &model::Session) -> Option<String> {
        (s.size > 0).then(|| format!("{} tokens", model::short_count(s.size)))
    }

    /// How the session ends, while the agent asks: its options and a field for words of the owner's
    /// own, which the agent does. `place` is the bar it is drawn in.
    fn end_ui(&self, ui: &mut egui::Ui, session: u64, place: &str) {
        let Some(q) = model::end_question(&self.input, session) else {
            return;
        };
        ui.add_space(4.0);
        let title = theme::heavy(ui, "finished: choose how it ends");
        ui.label(title.color(model::Mode::Ready.color()));
        ui.add(egui::Label::new(&q.text).wrap());
        if q.awaits == model::Awaits::Terminal {
            ui.label("Claude Code asks it in its terminal: answer there");
            return;
        }
        ui.add_space(4.0);
        self.answer_ui(ui, session, q, place, "or say what to do");
        ui.add_space(4.0);
    }

    /// What the agent of the session `session` proposes and asks in plan mode, a line for each: a click
    /// focuses its card, and the right bar has the rest. A declined proposal has no card: it is
    /// restored here. Nothing of it is in `tf.md` before the approval of the plan.
    fn plan_ui(&self, ui: &mut egui::Ui, session: u64, select: &mut Option<u64>) {
        let Some(plan) = self.input.plans.iter().find(|p| p.session == session) else {
            return;
        };
        // how the session ends is no part of the plan (`end_ui`)
        let questions: Vec<_> = plan.questions.iter().filter(|q| !q.ends).collect();
        if plan.proposals.is_empty() && plan.drafts.is_empty() && questions.is_empty() {
            return;
        }
        let muted = colors().muted;
        ui.add_space(4.0);
        ui.label(theme::heavy(ui, "plan, not written yet").small());
        for d in &plan.drafts {
            let text = RichText::new(format!("draft {}  {}", d.id, d.title));
            if self.task_link(ui, None, text, d.id, true).clicked() {
                *select = Some(d.id);
            }
        }
        for p in &plan.proposals {
            let text = RichText::new(format!("{}  {}", p.key, p.title));
            if p.declined {
                ui.horizontal_wrapped(|ui| {
                    ui.label(text.strikethrough().color(muted));
                    if ui.small_button("restore").clicked() {
                        Self::say(session, "restore", p.key.clone());
                    }
                });
                continue;
            }
            if self.task_link(ui, None, text, p.card, true).clicked() {
                *select = Some(p.card);
            }
        }
        for q in questions {
            if self.asked_ui(ui, q) {
                *select = Some(q.card);
            }
        }
    }

    /// A question of a plan as a link to its card, where it is answered. True when it is clicked.
    fn asked_ui(&self, ui: &mut egui::Ui, q: &model::PlanQuestion) -> bool {
        let mark = match q.awaits {
            model::Awaits::No => RichText::new("answered").color(colors().muted),
            _ => theme::heavy(ui, "awaiting answer"),
        };
        let mark = Word {
            check: false,
            text: mark,
        };
        let text = RichText::new(format!("{}  {}", q.key, q.text));
        self.task_link(ui, Some(mark), text, q.card, true).clicked()
    }

    /// The right bar for a card of a plan: a proposal, or a question with its answers.
    fn plan_card_ui(&mut self, ui: &mut egui::Ui, task: &model::Task, card: &model::PlanCard) {
        let session = card.session;
        let plan = self
            .input
            .plans
            .iter()
            .find(|p| p.session == session)
            .cloned();
        let Some(plan) = plan else { return };
        let muted = colors().muted;
        ui.label(
            RichText::new(format!("{}  {}", card.key, task.status().0))
                .color(task.color())
                .monospace(),
        );
        let hint = "of a plan: it is in no tf.md before the plan is approved";
        ui.add(egui::Label::new(RichText::new(hint).small().color(muted)).wrap());
        ui.add_space(6.0);
        if let Some(q) = plan.questions.iter().find(|q| q.key == card.key) {
            // the questions of one call go to the model together
            let others = plan
                .questions
                .iter()
                .filter(|x| x.key != q.key && x.awaits == model::Awaits::Page);
            self.question_ui(ui, session, q, others.count());
            return;
        }
        let Some(p) = plan.proposals.iter().find(|p| p.key == card.key) else {
            return;
        };
        ui.horizontal_wrapped(|ui| {
            for tag in &p.tags {
                ui.label(RichText::new(tag).color(theme::tag(tag)).monospace());
            }
            for a in &p.after {
                let text = RichText::new(format!("<{a}")).monospace();
                let of = plan.proposals.iter().find(|x| x.key == *a);
                match a.parse().ok().or(of.map(|x| x.card)) {
                    Some(id) => {
                        if self.task_link(ui, None, text, id, false).clicked() {
                            self.links.click.set(Some(id));
                        }
                    }
                    None => drop(ui.label(text.color(muted))),
                }
            }
        });
        ui.label("title");
        let id = egui::Id::unique(("plan title", session, &p.key));
        let (text, r) = kept_input(ui, id, "", &p.title);
        if r.lost_focus() && !text.trim().is_empty() && text.trim() != p.title {
            Self::say(session, "edit", format!("{} {}", p.key, text.trim()));
        }
        if !r.has_focus() {
            ui.data_mut(|d| d.remove_temp::<String>(id));
        }
        let hint = "it is not written when the plan is approved; the session card restores it";
        if ui.button("decline").on_hover_text(hint).clicked() {
            Self::say(session, "decline", p.key.clone());
        }
        ui.separator();
        let text = format!("# {}\n\n{}", p.title, p.desc);
        self.markdown
            .show(ui, (&self.input, self.updates), &self.links, &text);
    }

    /// A question: its text, the options the model offers and, last, a field for an answer of the
    /// owner's own. A click on an option answers; with `multi` the marked ones go with `send`.
    /// `others` questions of the plan wait too.
    fn question_ui(
        &mut self,
        ui: &mut egui::Ui,
        session: u64,
        q: &model::PlanQuestion,
        others: usize,
    ) {
        let muted = colors().muted;
        if !q.header.is_empty() {
            ui.label(RichText::new(&q.header).small().strong().color(muted));
        }
        self.markdown
            .show(ui, (&self.input, self.updates), &self.links, &q.text);
        ui.add_space(6.0);
        self.ask_ui(ui, session, q, others, "bar");
    }

    /// The questions `asked` of the session `session` in its view or in the one of a task (`place`), where they are
    /// answered as on their cards: an open one has its options, an answered one its answer.
    fn asks_ui<'a>(
        &self,
        ui: &mut egui::Ui,
        session: u64,
        asked: impl Iterator<Item = &'a model::PlanQuestion>,
        place: &str,
    ) {
        let asked: Vec<_> = asked.collect();
        for q in &asked {
            let waits =
                |x: &&&model::PlanQuestion| x.key != q.key && x.awaits == model::Awaits::Page;
            let others = asked.iter().filter(waits).count();
            ui.add_space(6.0);
            let heavy = q.answer.is_empty();
            let look = |t: RichText| if heavy { t.strong() } else { t };
            self.line(ui, &q.text, look);
            ui.push_id(("ask", place, &q.key), |ui| {
                self.ask_ui(ui, session, q, others, place)
            });
        }
        if !asked.is_empty() {
            ui.add_space(6.0);
        }
    }

    /// What stands under the text of a question: its answer, its options and the field for another one. `place`
    /// is where: `bar` for its own card, which also says what was offered.
    fn ask_ui(
        &self,
        ui: &mut egui::Ui,
        session: u64,
        q: &model::PlanQuestion,
        others: usize,
        place: &str,
    ) {
        let muted = colors().muted;
        // the line is there before the answer is: the options under it keep their place
        let (text, color) = match q.answer.as_str() {
            "" => ("not answered yet".to_string(), muted),
            answer => (format!("answered: {answer}"), model::State::Done.color()),
        };
        ui.add(egui::Label::new(RichText::new(text).color(color)).wrap());
        if !q.answer.is_empty() {
            let open = q.change && self.change_ui(ui, session, q, place);
            let small = |ui: &mut egui::Ui, text: &str| {
                ui.add(egui::Label::new(RichText::new(text).small().color(muted)).wrap());
            };
            let of = self.session(session);
            if of.is_some_and(|s| !s.groomings.is_empty()) {
                small(
                    ui,
                    "the model gets it with `groom again`; `accept as is` writes it under the text",
                );
            } else if others > 0 {
                let text = format!("sent to the model with the answers of the other {others}");
                small(ui, &text);
            }
            if q.changed {
                small(
                    ui,
                    "changed: the agent gets it with its next question or plan",
                );
            }
            if open || place != "bar" {
                return;
            }
        }
        // what the model asked and got is said
        if q.awaits != model::Awaits::Page {
            if q.awaits == model::Awaits::Terminal {
                ui.label("Claude Code asks it in its terminal: answer there");
            }
            for o in &q.options {
                ui.add(
                    egui::Label::new(RichText::new(format!("· {}", o.label)).color(muted)).wrap(),
                );
            }
            return;
        }
        self.answer_ui(ui, session, q, place, "your own answer");
    }

    /// The button that opens the options of an answered question again, and them while it is open: until
    /// the answer is another one. Whether it is open.
    fn change_ui(
        &self,
        ui: &mut egui::Ui,
        session: u64,
        q: &model::PlanQuestion,
        place: &str,
    ) -> bool {
        let id = egui::Id::unique(("plan change", place, session, &q.key));
        let opened = ui.data(|d| d.get_temp::<String>(id));
        let mut open = opened.is_some_and(|answer| answer == q.answer);
        let text = if open {
            "keep the answer"
        } else {
            "change the answer"
        };
        let hint =
            "until the plan is approved: a plan that waits for its approval goes back to the \
                    agent at once, which plans again with the new answer";
        ui.add_space(4.0);
        if ui.button(text).on_hover_text(hint).clicked() {
            open = !open;
            // closed is open for no answer there is
            let of = if open {
                q.answer.clone()
            } else {
                String::new()
            };
            ui.data_mut(|d| d.insert_temp(id, of));
        }
        if open {
            ui.add_space(6.0);
            let place = format!("change {place}");
            self.answer_ui(ui, session, q, &place, "your own answer");
        }
        open
    }

    /// The options of a question and the field for an answer of the owner's own, which says `hint`
    /// while it is empty. `place` tells two of the same question on the page apart.
    fn answer_ui(
        &self,
        ui: &mut egui::Ui,
        session: u64,
        q: &model::PlanQuestion,
        place: &str,
        hint: &str,
    ) {
        let muted = colors().muted;
        let answer = |text: String| Self::say(session, "answer", format!("{} {text}", q.key));
        let marked_id = egui::Id::unique(("plan marked", place, session, &q.key));
        // an answer that is changed starts from the one there is
        let given = |label: &String| q.answer.split(", ").any(|a| a == label);
        let given =
            |i: &usize| q.answer == q.options[*i].label || q.multi && given(&q.options[*i].label);
        let given: BTreeSet<usize> = (0..q.options.len()).filter(given).collect();
        let marked = ui.data(|d| d.get_temp(marked_id));
        let mut marked: BTreeSet<usize> = match q.multi {
            true => marked.unwrap_or_else(|| given.clone()),
            false => BTreeSet::new(),
        };
        for (i, o) in q.options.iter().enumerate() {
            if q.multi {
                let ink = ui.visuals().strong_text_color();
                let mut on = marked.contains(&i);
                if ui
                    .checkbox(&mut on, option_text(ui, &o.label, ink))
                    .changed()
                {
                    if on {
                        marked.insert(i);
                    } else {
                        marked.remove(&i);
                    }
                }
            } else {
                let (danger, _) = model::Danger::of(&o.label);
                // the answer there is looks as every choice that is picked (`theme::choice`)
                let on = given.contains(&i);
                let ink = if on {
                    colors().ink
                } else {
                    ui.visuals().strong_text_color()
                };
                let mut b = egui::Button::new(option_text(ui, &o.label, ink)).wrap();
                if on {
                    b = b.fill(colors().text);
                }
                if let Some(danger) = danger {
                    b = b.stroke(egui::Stroke::new(1.0, danger.color()));
                }
                let b = b.min_size(egui::vec2(ui.available_width(), 28.0));
                if ui.add(b.selected(on)).clicked() {
                    answer(o.label.clone());
                }
            }
            if !o.desc.is_empty() {
                let text = RichText::new(&o.desc).small().color(muted);
                ui.add(egui::Label::new(text).wrap());
            }
            ui.add_space(4.0);
        }
        ui.data_mut(|d| d.insert_temp(marked_id, marked.clone()));
        let id = egui::Id::unique(("plan answer", place, session, &q.key));
        let (text, r) = kept_input(ui, id, hint, "");
        let own = text.trim().to_string();
        let mut all: Vec<String> = marked.iter().map(|i| q.options[*i].label.clone()).collect();
        all.extend(Some(own).filter(|t| !t.is_empty()));
        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        ui.horizontal_wrapped(|ui| {
            let send = ui.add_enabled(!all.is_empty(), egui::Button::new("send"));
            if send.clicked() || (enter && !all.is_empty()) {
                answer(all.join(", "));
                ui.data_mut(|d| {
                    d.remove_temp::<String>(id);
                    d.remove_temp::<BTreeSet<usize>>(marked_id);
                });
            }
            // an answered question waits for nobody
            if q.answer.is_empty() {
                self.terminal_button(ui, session);
            }
        });
    }

    /// The right bar for a session: what it is and its tasks by state, with no links; its plan when
    /// one is ready, open until it is approved; its log. How the session ends is asked above all of
    /// it, where no scroll moves it away.
    fn session_summary_ui(&mut self, ui: &mut egui::Ui, s: &model::Session) {
        let muted = colors().muted;
        let cards = model::session_cards(&self.input, s);
        let of = self.input.nodes.iter().filter(|t| cards.contains(&t.id));
        let tasks: Vec<model::Task> = of.cloned().collect();
        if s.ended.is_none() && model::end_question(&self.input, s.id).is_some() {
            let area = egui::ScrollArea::vertical()
                .max_height(ui.available_height() * 0.5)
                .auto_shrink([false, true]);
            let key = format!("end {}", s.id);
            memory::scroll(ui, &key, area, |ui| self.end_ui(ui, s.id, "summary"));
            ui.separator();
        }
        let mut click = None;
        let area = egui::ScrollArea::vertical().auto_shrink([false, false]);
        memory::scroll(ui, &format!("session {}", s.id), area, |ui| {
            self.title_ui(ui, s);
            self.next_ui(ui, s, "summary", None);
            // the ones of a grooming are beside its result
            if s.ended.is_none() && s.groomings.is_empty() {
                let plan = self.input.plans.iter().filter(|p| p.session == s.id);
                let asked = plan.flat_map(|p| &p.questions).filter(|q| !q.ends);
                self.asks_ui(ui, s.id, asked, "summary");
            }
            if let Some(started) = &s.agent {
                self.started_ui(ui, started);
            }
            Self::model_ui(ui, s);
            click = self.progress_ui(ui, &progress::of_session(s, now_secs()));
            self.bare_ui(ui, s);
            ui.label(RichText::new(&s.root).small().monospace().color(muted));
            self.session_id_ui(ui, &s.claude, &s.resume);
            self.commits_ui(ui, &s.commits);
            Self::stats_ui(ui, s);
            ui.add_space(6.0);
            let count = |of: &dyn Fn(&&model::Task) -> bool| tasks.iter().filter(of).count();
            let awaits = count(&|t| {
                let of = t.plan.as_ref();
                of.is_some_and(|p| p.awaits != model::Awaits::No)
            });
            let real = count(&|t| t.plan.is_none());
            let mut line = format!("{real} tasks");
            if real < tasks.len() {
                line.push_str(&format!(", {} of the plan", tasks.len() - real));
            }
            if awaits > 0 {
                line.push_str(&format!(", {awaits} await your answer"));
            }
            ui.label(line);
            ui.add_space(6.0);
            for t in &tasks {
                let mark = if t.progress.is_empty() { "· " } else { "" };
                let text = RichText::new(format!("{mark}{}", t.title));
                ui.horizontal(|ui| {
                    progress::signs(ui, t);
                    if self
                        .task_link(ui, Some(state_word(t)), text, t.id, false)
                        .clicked()
                    {
                        click = Some(progress::Click::Task(t.id));
                    }
                });
            }
            if !s.plan.is_empty() {
                ui.separator();
                // the approval folds it: before and after it are two headers
                let waits = s.mode == Some(model::Mode::Ready) || s.saved.is_some();
                let key = format!("plan {} {waits}", s.id);
                let title = theme::heavy(ui, "plan");
                memory::fold(ui, &key, title, waits, |ui| {
                    self.markdown
                        .show(ui, (&self.input, self.updates), &self.links, &s.plan);
                });
            }
            self.hooks_ui(ui, s);
            self.log_ui(ui, s.id);
            self.talk_ui(ui, s);
        });
        self.progress_click(ui, click);
    }

    /// A click on a task or a session in a progress focuses it.
    fn progress_click(&mut self, ui: &egui::Ui, click: Option<progress::Click>) {
        let now = ui.input(|i| i.time);
        match click {
            Some(progress::Click::Task(id)) => self.focus_on(id, now),
            Some(progress::Click::Session(id)) => self.focus_session(id, now),
            None => {}
        }
    }

    /// What the session hooks said last, each folded under its name; a call that failed is a small
    /// line that is always there.
    fn hooks_ui(&mut self, ui: &mut egui::Ui, s: &model::Session) {
        let says = |h: &&model::HookText| !h.text.is_empty() || !h.failed.is_empty();
        for h in s.hooks.iter().filter(says) {
            ui.separator();
            if !h.text.is_empty() {
                let title = theme::heavy(ui, format!("hook {}", h.name));
                memory::fold(
                    ui,
                    &format!("hook {} {}", s.id, h.name),
                    title,
                    false,
                    |ui| {
                        let at = RichText::new(clock(h.at, now_secs())).small();
                        ui.label(at.color(colors().muted));
                        self.markdown
                            .show(ui, (&self.input, self.updates), &self.links, &h.text);
                    },
                );
            }
            if !h.failed.is_empty() {
                let text = format!("the hook {} failed: {}", h.name, h.failed);
                let text = RichText::new(text).small().color(colors().warn);
                ui.add(egui::Label::new(text).wrap());
            }
        }
    }

    /// What the session used so far: the time its agent worked, the tokens and their cost, in all,
    /// while it planned, while it implemented, and of the service model beside it, each with its models
    /// under it.
    fn stats_ui(ui: &mut egui::Ui, s: &model::Session) {
        if s.stats.is_none() && s.service.is_empty() {
            return;
        }
        let [plan, work] = s.stats.clone().unwrap_or_default();
        ui.add_space(6.0);
        let all = model::sum(plan.iter().chain(&work).chain(&s.service));
        let (tokens, cost) = (model::short_count(all.tokens()), model::short_cost(all));
        let title = format!("stats · {tokens} tokens · {cost}");
        memory::fold(ui, &format!("stats {}", s.id), title, false, |ui| {
            let grid = egui::Grid::new(("session stats", s.id)).num_columns(6);
            grid.spacing([14.0, 2.0]).show(ui, |ui| {
                let heads = [
                    ("", ""),
                    (
                        "time",
                        "how long the agent worked; the time it waited for you is not counted. \
                     Subagents work beside it and have no time of their own",
                    ),
                    ("new in", "input tokens the model read for the first time"),
                    (
                        "cached",
                        "input tokens that came from the cache, the cheapest ones",
                    ),
                    ("out", "tokens the model wrote"),
                    ("cost", COST_HINT),
                ];
                for (name, hint) in heads {
                    let head = ui.label(RichText::new(name).small().color(colors().muted));
                    if !hint.is_empty() {
                        head.on_hover_text(hint);
                    }
                }
                ui.end_row();
                let all = model::by_model(&[&plan, &work, &s.service]);
                let mut blocks = vec![
                    ("total", &all),
                    ("planning", &plan),
                    ("implementation", &work),
                ];
                blocks.extend((!s.service.is_empty()).then_some(("service", &s.service)));
                for (name, models) in blocks {
                    Self::used_ui(ui, name, model::sum(models), None);
                    // an answer Claude Code wrote by itself has no tokens: its time is in the sum only
                    for m in models.iter().filter(|m| m.used.tokens() > 0) {
                        let name = match m.model.as_str() {
                            "" => "unknown model",
                            name => name,
                        };
                        Self::used_ui(ui, &format!("   {name}"), m.used, Some(colors().muted));
                    }
                }
                // under the models: what was done while each skill was the one that was loaded last
                if !s.skills.is_empty() {
                    let head = ui.label(RichText::new("skills").small().strong());
                    head.on_hover_text(SKILLS_HINT);
                    ui.end_row();
                }
                for k in &s.skills {
                    Self::skill_ui(ui, k);
                }
            });
            if !s.code.is_empty() {
                ui.add_space(4.0);
                let head = ui.label(RichText::new("code index").small().strong());
                head.on_hover_text(CODE_HINT);
            }
            for (command, uses, secs, size) in &s.code {
                let time = model::short_time(*secs);
                let size = model::short_count(*size);
                let text = format!("{command} ×{uses} · {time} · {size} chars");
                ui.horizontal(|ui| {
                    ui.add_space(8.0);
                    ui.label(RichText::new(text).small());
                });
            }
        });
    }

    /// The row of a skill: its name, how often it was used, a badge for a custom one, and the numbers.
    fn skill_ui(ui: &mut egui::Ui, k: &model::Skill) {
        let name = match k.name.as_str() {
            "" => "no skill",
            name => name,
        };
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.add_space(8.0);
            ui.label(RichText::new(name).small());
            if k.uses > 0 {
                let uses = RichText::new(format!("×{}", k.uses)).small();
                let uses = ui.label(uses.color(colors().muted));
                uses.on_hover_text("how often it was called, typed or read");
            }
            if k.custom {
                let badge = ui.add(chip("custom", colors().teal));
                badge.on_hover_text("a custom skill of yours, in `.claude/skills` beside a `.tf`");
            }
        });
        if k.used == model::Used::default() {
            // only its file was read: no answer is marked with it
            for _ in 0..5 {
                ui.label(RichText::new("–").small().color(colors().muted));
            }
            ui.end_row();
            return;
        }
        Self::cells_ui(ui, k.used, None);
    }

    /// A row of the table of a session, of a model in the colour `color`.
    fn used_ui(ui: &mut egui::Ui, name: &str, u: model::Used, color: Option<Color32>) {
        let name = RichText::new(name).small();
        ui.label(match color {
            Some(color) => name.color(color),
            None => name,
        });
        Self::cells_ui(ui, u, color);
    }

    /// The numbers of a row of that table, and its end.
    fn cells_ui(ui: &mut egui::Ui, u: model::Used, color: Option<Color32>) {
        let cell = |ui: &mut egui::Ui, text: RichText| {
            let text = text.small();
            ui.label(match color {
                Some(color) => text.color(color),
                None => text,
            });
        };
        let time = match u.secs {
            0 => "–".to_string(),
            secs => model::short_time(secs),
        };
        cell(ui, RichText::new(time).monospace());
        for n in [u.fresh, u.cached, u.out] {
            cell(ui, RichText::new(model::short_count(n)).monospace());
        }
        cell(ui, RichText::new(model::short_cost(u)).monospace());
        ui.end_row();
    }

    /// Under the log of a session that ended: the owner goes on talking in its conversation. The session stays
    /// ended, and the answer comes in the log. The words are kept until the ui took them.
    fn talk_ui(&mut self, ui: &mut egui::Ui, s: &model::Session) {
        if s.ended.is_none() || !(s.talks || s.answers || !s.mute.is_empty()) {
            return;
        }
        let small = |text: &str, color| RichText::new(text).small().color(color);
        let muted = colors().muted;
        ui.add_space(6.0);
        if !s.unanswered.is_empty() {
            let text = small(&s.unanswered, colors().warn);
            ui.add(egui::Label::new(text).wrap());
        }
        if s.answers {
            Self::look_ui(ui, true, "the agent answers...", "");
            return;
        }
        if !s.talks {
            let text = format!("this conversation cannot go on here: {}", s.mute);
            self.line(ui, &text, |t| t.small().color(muted));
            return;
        }
        let id = egui::Id::unique(("talk", s.id));
        let sent = id.with("sent");
        let refused = self.start_refused.as_ref().is_some_and(|r| r.0 == s.id);
        if refused {
            let words: Option<String> = ui.data_mut(|d| d.remove_temp(sent));
            if let Some(words) = words {
                ui.data_mut(|d| d.insert_temp(id, words));
            }
        }
        let hint = "go on talking: ask, or say what is wrong or missing";
        let (text, r) = kept_text(ui, id, hint, "");
        let keys = |i: &egui::InputState| i.modifiers.command && i.key_pressed(egui::Key::Enter);
        let enter = r.has_focus() && ui.input(keys);
        ui.horizontal_wrapped(|ui| {
            let some = !text.trim().is_empty();
            let hint = "the agent of this session answers in the log, and may do all it may in a terminal (cmd or ctrl \
                        and enter). The session stays ended; new work becomes a draft of it, which you plan when you want";
            let send = ui.add_enabled(some, egui::Button::new("send"));
            if send.on_hover_text(hint).clicked() || some && enter {
                self.start_refused = None;
                let words = text.trim().to_string();
                ui.data_mut(|d| {
                    d.remove_temp::<String>(id);
                    d.insert_temp(sent, words.clone());
                });
                Self::say(s.id, "talk", words);
            }
            if let Some(size) = Self::size_of(s) {
                ui.label(small(&format!("reads its conversation again ({size})"), muted));
            }
        });
        // the refusal of a start stands beside its button
        if s.saved.is_none() && s.left.is_none() {
            self.refused_ui(ui, s);
        }
    }

    /// The log of the session `session`, the oldest entry first; it stays at the newest one until the
    /// owner scrolls up. A plan is folded. The whole log folds too.
    fn log_ui(&mut self, ui: &mut egui::Ui, session: u64) {
        let Some((_, log)) = self
            .log
            .as_ref()
            .filter(|(g, l)| *g == session && !l.is_empty())
        else {
            return;
        };
        let muted = colors().muted;
        ui.separator();
        // asked before the header, which clips what is under it while it opens
        let height = (ui.clip_rect().height() * 0.7).max(200.0);
        let title = theme::heavy(ui, "log");
        memory::fold_wide(ui, &format!("log {session}"), title, true, |ui| {
            let area = egui::ScrollArea::vertical()
                .max_height(height)
                // inside another scroll area only what is left of the screen is available, which is
                // nothing under a long plan: the height is asked for
                .min_scrolled_height(height)
                .auto_shrink([false, true]);
            memory::scroll_end(ui, &format!("log {session}"), area, |ui| {
                for e in log {
                    let (who, color) = match e.kind {
                        model::Said::Owner => ("you", colors().blue),
                        model::Said::Agent => ("agent", muted),
                        model::Said::Answer => ("your answer", colors().blue),
                        model::Said::Plan => ("plan", model::State::Planning.color()),
                        model::Said::Tf => ("tf", colors().teal),
                    };
                    ui.push_id(e.pos, |ui| {
                            ui.add_space(6.0);
                            // the calls of tf say what they do
                            let who = match (e.kind, &e.tf) {
                                (model::Said::Plan, _) => format!("{who} {}", e.head),
                                (model::Said::Tf, Some(c)) if !c.calls.is_empty() => {
                                    c.what().join("\n")
                                }
                                _ => who.to_string(),
                            };
                            ui.horizontal_wrapped(|ui| {
                                let who = RichText::new(who).small().strong().color(color);
                                ui.add(egui::Label::new(who).wrap());
                                ui.label(
                                    RichText::new(clock(e.at, now_secs())).small().color(muted),
                                );
                            });
                            let cache = &mut self.markdown;
                            match e.kind {
                                model::Said::Tf => {
                                    let calls = e.tf.clone().unwrap_or_default();
                                    if !calls.goal.is_empty() {
                                        let goal = RichText::new(&calls.goal).small().color(muted);
                                        ui.add(egui::Label::new(goal).wrap());
                                    }
                                    let size = model::short_count(calls.size);
                                    let title = match calls.mixed {
                                        true => "calls".to_string(),
                                        false => format!("output ({size} chars)"),
                                    };
                                    let title = RichText::new(title).small();
                                    let key = format!("output {session} {}", e.pos);
                                    memory::fold(ui, &key, title, false, |ui| {
                                        for text in [&calls.lines(), &e.text] {
                                            if !text.trim().is_empty() {
                                                let text = model::code_block(text);
                                                cache.show(ui, (&self.input, self.updates), &self.links, &text);
                                            }
                                        }
                                        if calls.mixed {
                                            let text = format!(
                                                "the output is mixed with other commands ({size} chars)"
                                            );
                                            let text = RichText::new(text).small().color(muted);
                                            ui.add(egui::Label::new(text).wrap());
                                        }
                                    });
                                }
                                model::Said::Plan if e.text.is_empty() => {}
                                model::Said::Plan => {
                                    let key = format!("said plan {session} {}", e.pos);
                                    memory::fold(ui, &key, "the plan", false, |ui| {
                                        cache.show(ui, (&self.input, self.updates), &self.links, &e.text);
                                    });
                                }
                                _ => {
                                    if !e.head.is_empty() {
                                        let head = RichText::new(&e.head).small().color(muted);
                                        ui.add(egui::Label::new(head).wrap());
                                    }
                                    cache.show(ui, (&self.input, self.updates), &self.links, &e.text);
                                }
                            }
                        });
                }
            });
        });
    }

    /// An agent the ui started in the background: its name, its model and what went wrong.
    fn started_ui(&self, ui: &mut egui::Ui, a: &model::Started) {
        use model::AgentState::*;
        let muted = colors().muted;
        let mut text = a.name.clone();
        if !a.model.is_empty() {
            text.push_str(&format!(" · {}", a.model));
        }
        // how far it is stands in the progress; what that does not say stands here
        let color = match a.state {
            Stopped | Resumed | Failed => {
                text.push_str(&format!(" · {}", a.state.name()));
                a.state.color()
            }
            Planning | Ready | Implementing | Done => muted,
        };
        ui.label(RichText::new(text).color(color));
        if !a.note.is_empty() {
            ui.add(egui::Label::new(RichText::new(&a.note).small().color(muted)).wrap());
        }
        if a.state == model::AgentState::Failed && !a.log.is_empty() {
            ui.label(RichText::new(&a.log).small().monospace().color(muted));
        }
    }

    /// The id of a Claude Code session, short, on a row of its own: a click copies the line that
    /// resumes it (`resume`), to paste in a terminal; the row says `copied` for a moment. Nothing
    /// when the ui does not know the session.
    fn session_id_ui(&self, ui: &mut egui::Ui, claude: &str, resume: &str) {
        if claude.is_empty() || resume.is_empty() {
            return;
        }
        let short: String = claude.chars().take(8).collect();
        let hint = format!(
            "click to copy the command that opens it in a terminal:\n{resume}\n\
             an agent that runs it in the background ends, and the terminal goes on with its work"
        );
        self.copy_row(ui, &format!("session {short}"), resume, &hint);
    }

    /// The commits, a row for each: a click copies the hash.
    fn commits_ui(&self, ui: &mut egui::Ui, commits: &[String]) {
        for c in commits {
            self.copy_row(ui, &format!("commit {c}"), c, "click to copy the hash");
        }
    }

    /// A small row that copies `what` at a click and says `copied` for a moment.
    fn copy_row(&self, ui: &mut egui::Ui, text: &str, what: &str, hint: &str) {
        let now = ui.input(|i| i.time);
        let copied = self
            .copied
            .borrow()
            .as_ref()
            .is_some_and(|(line, at)| line == what && now - at < 1.5);
        let text = if copied {
            format!("{text}  copied")
        } else {
            text.to_string()
        };
        let color = if copied {
            colors().green
        } else {
            colors().muted
        };
        let row = egui::Label::new(RichText::new(text).small().monospace().color(color))
            .sense(egui::Sense::click());
        if ui
            .add(row)
            .on_hover_text(hint)
            .on_hover_cursor(egui::CursorIcon::Copy)
            .clicked()
        {
            ui.ctx().copy_text(what.to_string());
            *self.copied.borrow_mut() = Some((what.to_string(), now));
        }
        if copied {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(300));
        }
    }

    /// The bar of the sessions, while it is `open`. A width that is dragged stays; dragged under the least one the
    /// bar hides, and has the width from before the drag when it opens again. Returns where it is.
    fn sessions_bar(
        ui: &mut egui::Ui,
        open: &mut bool,
        content: impl FnOnce(&mut egui::Ui),
    ) -> Option<egui::Rect> {
        let bar = egui::Panel::left("sessions")
            .default_size(280.0)
            .min_size(SESSIONS_MIN)
            .show_collapsible(ui, open, |ui| {
                theme::quiet(ui, |ui| in_the_room(ui, content))
            });
        bar.map(|b| b.response.rect)
    }

    /// The right bar: it opens at a third of the page and keeps the width the owner drags it to. It hides as
    /// the one of the sessions. Returns where it is.
    fn details_bar(
        ui: &mut egui::Ui,
        open: &mut bool,
        content: impl FnOnce(&mut egui::Ui),
    ) -> Option<egui::Rect> {
        let bar = egui::Panel::right("details")
            .default_size((ui.ctx().content_rect().width() / 3.0).max(DETAILS_MIN))
            .min_size(DETAILS_MIN)
            .show_collapsible(ui, open, |ui| {
                theme::quiet(ui, |ui| in_the_room(ui, content))
            });
        bar.map(|b| b.response.rect)
    }

    /// The way back to a hidden bar: a chevron over the bottom corner of the graph, where the bar comes from. An
    /// open bar has none: it is hidden by dragging its edge.
    fn bar_toggles(&mut self, ctx: &egui::Context, rect: egui::Rect) {
        const MARGIN: f32 = 12.0;
        if !self.left_open {
            let area = egui::Area::new(egui::Id::unique("toggle-left"))
                .fixed_pos(rect.left_bottom() + egui::vec2(MARGIN, -MARGIN))
                .pivot(egui::Align2::LEFT_BOTTOM)
                .order(egui::Order::Foreground);
            let shown = area.show(ctx, |ui| chevron(ui, 1.0, "open the sessions (key `[`)"));
            self.left_open = shown.inner.clicked();
        }
        if !self.right_open {
            let area = egui::Area::new(egui::Id::unique("toggle-right"))
                .fixed_pos(rect.right_bottom() - egui::vec2(MARGIN, MARGIN))
                .pivot(egui::Align2::RIGHT_BOTTOM)
                .order(egui::Order::Foreground);
            let shown = area.show(ctx, |ui| {
                let row = ui.horizontal(|ui| {
                    // the row of the account is in the details: its dot stands here while they are hidden
                    account_dot(ui, &self.input.account);
                    chevron(ui, -1.0, "open the details (key `]`)")
                });
                row.inner
            });
            self.right_open = shown.inner.clicked();
        }
    }

    /// The layers over the top of the graph: a row for every task, and one for each saved layer under it. The row
    /// of the base in use goes on with the levels over it. A chip says what opened its level; the open level has
    /// the golden border.
    fn layers_ui(&mut self, ctx: &egui::Context, rect: egui::Rect) {
        let (now, shift) = ctx.input(|i| (i.time, i.modifiers.shift));
        let picks = self.layer_picks();
        let base = self.levels.custom().map(|s| s.id);
        let (mut clicked, mut deleted, mut picked) = (None, None, None::<egui::Rect>);
        egui::Area::new(egui::Id::unique("layers"))
            .fixed_pos(rect.left_top() + egui::vec2(8.0, 8.0))
            .order(egui::Order::Middle)
            .show(ctx, |ui| {
                ui.set_max_width((rect.width() - 16.0).max(40.0));
                let saved = self.levels.saved().iter().map(|s| Some(s.id));
                for row in std::iter::once(None).chain(saved) {
                    let levels = if row == base {
                        self.levels.stack().len()
                    } else {
                        0
                    };
                    let line = egui::ScrollArea::horizontal().id_salt(("layers", row));
                    line.show(ui, |ui| {
                        ui.horizontal(|ui| {
                            for depth in 0..=levels {
                                let look = ChipLook {
                                    open: row == base && depth == levels,
                                    dim: row != base,
                                    picked: picks.is_some_and(|(of, from, to)| {
                                        of == row && (from..=to).contains(&depth)
                                    }),
                                };
                                let (r, gone) = self.layer_chip(ui, (row, depth), look);
                                if look.picked {
                                    picked = Some(picked.map_or(r.rect, |p| p.union(r.rect)));
                                }
                                if r.clicked() {
                                    clicked = Some((row, depth));
                                }
                                deleted = row.filter(|_| gone).or(deleted);
                            }
                        });
                    });
                }
            });
        self.naming_ui(ctx, picked, now);
        let was = (self.levels.changes, self.layer_pick);
        match (deleted, clicked) {
            (Some(id), _) => {
                let open = base == Some(id);
                self.levels.delete(id);
                if open {
                    self.session_landed = true;
                    self.left(now);
                }
            }
            (None, Some((row, depth))) if shift => self.pick_layer(row, depth),
            (None, Some((row, depth))) => self.go(row, depth, now),
            (None, None) => {}
        }
        if (self.levels.changes, self.layer_pick) != was {
            ctx.request_repaint();
        }
    }

    /// The input of the name over the selected chips, at `over`. Enter saves them, esc and a click beside it
    /// close it.
    fn naming_ui(&mut self, ctx: &egui::Context, over: Option<egui::Rect>, now: f64) {
        let (Some(mut name), Some(over)) = (self.naming.take(), over) else {
            return;
        };
        let (enter, esc) = ctx.input(|i| {
            let key = |k| i.key_pressed(k);
            (key(egui::Key::Enter), key(egui::Key::Escape))
        });
        let id = egui::Id::unique("layer-name");
        let area = egui::Area::new(egui::Id::unique("layer-naming"))
            .fixed_pos(over.left_top())
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_width(over.width().clamp(220.0, 420.0));
                    flat_input(ui, &mut name, "a name; none: its filters", id);
                    let hint = "enter saves the selected layers as one, esc closes";
                    ui.label(RichText::new(hint).small().weak());
                });
            });
        if enter {
            self.save_layers(&name, now);
            ctx.request_repaint();
            return;
        }
        let beside = ctx.input(|i| {
            let at = i.pointer.interact_pos();
            i.pointer.any_click() && at.is_some_and(|p| !area.response.rect.contains(p))
        });
        if esc || beside {
            ctx.request_repaint();
            return;
        }
        if !ctx.memory(|m| m.has_focus(id)) {
            ctx.memory_mut(|m| m.request_focus(id));
            ctx.request_repaint();
        }
        self.naming = Some(name);
    }

    /// A click on a chip of the list. A saved layer none of whose tasks is here does not open.
    fn go(&mut self, row: Option<u64>, depth: usize, now: f64) {
        self.count_levels();
        let layer = row.and_then(|id| self.levels.find(id));
        if layer.is_some_and(|s| s.level().set.is_empty()) {
            self.notice = Some(("no task is in this layer now", now + NOTICE_SECS));
            return;
        }
        let (was, base) = (self.levels.changes, self.levels.data().is_none());
        self.levels.go(row, depth);
        if self.levels.changes == was {
            return;
        }
        self.session_landed = true;
        if base && self.levels.data().is_some() {
            self.opened(Ok(()), base, now);
        } else {
            self.left(now);
        }
    }

    /// The chip `depth` of the row `row` (see `Levels::go`): what its level is made of, all in one outline, and
    /// how many tasks it has. A saved layer has an `x` under the pointer; returns whether it was clicked, too.
    fn layer_chip(
        &self,
        ui: &mut egui::Ui,
        (row, depth): (Option<u64>, usize),
        look: ChipLook,
    ) -> (egui::Response, bool) {
        const X: f32 = 12.0;
        let saved = row.filter(|_| depth == 0);
        let saved = saved.and_then(|id| self.levels.find(id));
        let level = match depth {
            0 => saved.map(levels::Saved::level),
            _ => self.levels.stack().get(depth - 1),
        };
        let values = match saved {
            Some(s) => self.saved_values(s),
            None => self.layer_values(level),
        };
        let line = match look {
            ChipLook { picked: true, .. } => colors().selected,
            ChipLook { open: true, .. } => colors().gold,
            _ => colors().muted.gamma_multiply(0.35),
        };
        let frame = egui::Frame::new()
            .fill(colors().panel)
            // always as wide, so that a chip does not move when it opens
            .stroke(egui::Stroke::new(2.0, line))
            .corner_radius(12.0)
            .inner_margin(egui::Margin::symmetric(4, 3));
        let drawn = ui.scope(|ui| {
            if look.dim && !look.picked {
                ui.multiply_opacity(0.5);
            }
            frame.show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for (text, color) in values {
                        ui.add(chip(&text, color).sense(egui::Sense::hover()));
                    }
                    let count = match level {
                        Some(l) => l.count(),
                        None => self.input.nodes.len().to_string(),
                    };
                    let count = egui::RichText::new(count).small().color(colors().muted);
                    ui.add(egui::Label::new(count).selectable(false));
                    if saved.is_some() {
                        ui.add_space(X - 4.0);
                    }
                })
            })
        });
        // the whole outline is the button
        let rect = drawn.inner.response.rect;
        let id = ui.scope_id().with(("layer", row, depth));
        let r = ui.interact(rect, id, egui::Sense::click());
        let mut gone = false;
        if saved.is_some() && r.contains_pointer() {
            let at = rect.with_min_x(rect.right() - X - 4.0);
            let x = ui.interact(at, id.with("x"), egui::Sense::click());
            let color = match x.hovered() {
                true => colors().text,
                false => colors().muted,
            };
            let font = egui::FontId::proportional(13.0);
            let center = egui::Align2::CENTER_CENTER;
            ui.painter().text(at.center(), center, "×", font, color);
            gone = x.on_hover_text("deletes this saved layer").clicked();
        }
        // the hint would lie over the input of the name
        let r = match self.naming {
            Some(_) => r,
            None => r.on_hover_text(self.layer_says((row, depth), level, saved)),
        };
        (r, gone)
    }

    /// The hint of a chip: its whole name, its numbers and what a click does.
    fn layer_says(
        &self,
        (row, depth): (Option<u64>, usize),
        level: Option<&levels::Level>,
        saved: Option<&levels::Saved>,
    ) -> String {
        let name = saved.and_then(|s| s.name.as_deref());
        let count = match level {
            Some(l) => l.count_says(),
            None => format!("{} tasks", self.input.nodes.len()),
        };
        let click = self.levels.says(row, depth);
        let save = match (level, saved) {
            (None, _) => "",
            (_, Some(_)) => "shift+click selects it, then ctrl+enter gives it a name",
            _ => "shift+click selects it, then ctrl+enter saves what is selected as one layer",
        };
        let lines = [name.unwrap_or_default(), &count, &click, save];
        let lines: Vec<&str> = lines.into_iter().filter(|l| !l.is_empty()).collect();
        lines.join("\n")
    }

    /// The chips of a saved layer, in gray as the one of every task: its name, else what its levels have.
    fn saved_values(&self, s: &levels::Saved) -> Vec<(String, Color32)> {
        if let Some(name) = &s.name {
            return vec![(short(name, 2 * LAYER_CHARS), colors().grey)];
        }
        let all = s.steps().iter().flat_map(|l| self.layer_values(Some(l)));
        all.map(|(text, _)| (text, colors().grey)).collect()
    }

    /// The texts and the colours of the chips of a level; None is the base.
    fn layer_values(&self, level: Option<&levels::Level>) -> Vec<(String, Color32)> {
        let Some(level) = level else {
            return vec![("all".into(), colors().grey)];
        };
        let cut = match &level.by {
            levels::By::Filter(cut) => cut,
            levels::By::Focus { ids, session } => {
                let session = session.as_ref().and_then(|(id, _)| self.session(*id));
                let first = self.input.nodes.iter().find(|t| ids.contains(&t.id));
                let (title, color) = match (session, first) {
                    (Some(s), _) => (model::session_name(&self.input, s), colors().blue),
                    (None, Some(t)) => (t.title.clone(), t.color()),
                    (None, None) => ("focus".into(), colors().grey),
                };
                return vec![(short(&title, LAYER_CHARS), color)];
            }
        };
        let mut out = Vec::new();
        for (by, of) in [
            (By::Text, &cut.texts),
            (By::Projects, &cut.projects),
            (By::Tags, &cut.tags),
        ] {
            for v in of.of() {
                out.push((short(v, LAYER_CHARS), by.color(v)));
            }
        }
        out.extend(cut.chips.on());
        let days = model::PRESETS.iter().zip(cut.presets.0);
        let days = days.filter(|(_, on)| *on);
        out.extend(days.map(|(p, _)| (p.name.to_string(), colors().grey)));
        if !cut.presets.any() && cut.uses(Facet::Time) {
            let end = |at: Option<u64>| at.map(model::utc).unwrap_or_default();
            let text = format!("{} - {}", end(cut.span.from), end(cut.span.to));
            out.push((text.trim().to_string(), colors().grey));
        }
        out
    }

    /// Why no level opened, over the top of the graph for a moment.
    fn notice_ui(&mut self, ctx: &egui::Context, rect: egui::Rect) {
        let now = ctx.input(|i| i.time);
        let Some((text, until)) = self.notice else {
            return;
        };
        if now >= until {
            self.notice = None;
            return;
        }
        egui::Area::new(egui::Id::unique("notice"))
            .fixed_pos(rect.center_top() + egui::vec2(0.0, 8.0))
            .pivot(egui::Align2::CENTER_TOP)
            .order(egui::Order::Foreground)
            .interactable(false)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    let text = RichText::new(text).color(colors().orange);
                    ui.add(egui::Label::new(text).extend());
                });
            });
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(until - now));
    }

    /// The tabs: `tasks` draws the tasks as the dependency tree, `areas` pulled together by their
    /// tags and projects, and `tags` the tags themselves.
    fn tabs_ui(&mut self, ui: &mut egui::Ui) {
        let mut next = self.view;
        ui.horizontal(|ui| {
            for view in View::ALL {
                let name = match next == view {
                    true => theme::heavy(ui, view.name()),
                    false => RichText::new(view.name()),
                };
                if theme::choice(ui, next == view, name).clicked() {
                    next = view;
                }
            }
        });
        self.set_view(next);
    }

    /// The search, the chips, the counters and the settings of the layout.
    fn filters_ui(&mut self, ui: &mut egui::Ui) {
        // the tab of the tags counts the tasks that pass, whatever is drawn of the others
        let of_tags = self.view == View::Tags;
        let shown = if of_tags {
            model::only(&self.input, &self.filtered())
        } else {
            self.shown()
        };
        let tags: BTreeSet<&String> = shown.nodes.iter().flat_map(|t| &t.tags).collect();
        let projects: BTreeSet<&String> = shown.nodes.iter().flat_map(|t| &t.projects).collect();
        let mut count = format!(
            "{} tasks · {} trees · {} tags · {} projects",
            shown.nodes.len(),
            model::trees(&shown),
            tags.len(),
            projects.len()
        );
        // filters that only fade: say how many of the drawn tasks they let through
        let filtered = self.filtered();
        let pass = shown.nodes.iter().filter(|t| filtered.contains(&t.id));
        let pass = pass.count();
        if pass < shown.nodes.len() {
            count = format!("{pass} match · {count}");
        }
        if search_ui(ui, "/") {
            self.open_overlay(Of::Tasks);
        }
        let now = ui.input(|i| i.time);
        // one row says how far a task is, one what it is, one how much it is wanted: a task passes when
        // all of them let it through. A row has the picks, or the values of the level that has it
        let cuts = self.levels.cuts();
        let was = cuts.fold(self.filters.chips, |all, (_, cut)| all.plus(cut.chips));
        let mut chips = was;
        let c = &mut chips;
        let status = [
            (&mut c.draft, model::State::Draft),
            (&mut c.todo, model::State::Todo),
            (&mut c.in_progress, model::State::InProgress),
            (&mut c.planning, model::State::Planning),
            (&mut c.planned, model::State::Planned),
            (&mut c.backlog, model::State::Backlog),
            (&mut c.done, model::State::Done),
            (&mut c.rip, model::State::Rip),
        ]
        .map(|(on, s)| (on, s.name(), s.color()));
        let kind = [
            (&mut c.task, model::Kind::Task),
            (&mut c.bug, model::Kind::Bug),
            (&mut c.question, model::Kind::Question),
            (&mut c.job, model::Kind::Job),
        ]
        .map(|(on, k)| (on, k.name(), k.color().unwrap_or(colors().muted)));
        chip_row(ui, "status", status);
        let priority = [
            (&mut c.high, model::Priority::High),
            (&mut c.medium, model::Priority::Medium),
            (&mut c.low, model::Priority::Low),
        ]
        .map(|(on, p)| (on, p.name(), p.color()));
        chip_row(ui, "type", kind);
        chip_row(ui, "priority", priority);
        for row in [Facet::Status, Facet::Kind, Facet::Priority] {
            if chips.row(row) != was.row(row) {
                self.free_row(row, now);
                self.filters.chips = self.filters.chips.with_row(row, chips);
            }
        }
        if let Some(axis) = self.axis.filter(|(first, last)| first < last) {
            self.time_ui(ui, axis, now);
        }
        self.apply_ui(ui, now);
        // what is chosen, under the rows and the button, which keep their place
        let f = &mut self.filters;
        let picks = [
            (By::Text, &mut f.text),
            (By::Projects, &mut f.projects),
            (By::Tags, &mut f.tags),
        ];
        for (by, pick) in picks {
            pick_ui(ui, pick, by, &self.input.tags);
        }
        self.level_values_ui(ui, now);
        ui.add(egui::Label::new(RichText::new(count).weak()).wrap());
        match self.view {
            View::Tasks | View::Tags => self.settings_ui(ui),
            View::Areas => self.areas_ui(ui),
        }
    }

    /// The buttons that make one level of all that is picked, with the number of its tasks, and that save it as a
    /// layer with the open levels under it. With no pick they are there and do nothing.
    fn apply_ui(&mut self, ui: &mut egui::Ui, now: f64) {
        let bare = self.filters.cut().is_empty();
        let found = self.filtered().len();
        ui.horizontal_wrapped(|ui| {
            let button = egui::Button::new(match bare {
                true => "apply".to_string(),
                false => found_text(found),
            });
            let hint = "open a level of all that is picked; the next filter works on its tasks";
            let r = ui.add_enabled(found > 0 && !bare, button);
            let none = match bare {
                true => "pick a filter first: this opens a level of what is picked",
                false => "no task passes",
            };
            let r = r.on_hover_text(hint).on_disabled_hover_text(none);
            ui.label(RichText::new("enter").small().weak());
            if r.clicked() {
                self.confirm(now);
                ui.ctx().request_repaint();
            }
            let custom = ui.add_enabled(found > 0 && !bare, egui::Button::new("apply custom"));
            let hint =
                "save the open levels and all that is picked as one layer, which stays in the list";
            let custom = custom.on_hover_text(hint).on_disabled_hover_text(none);
            ui.label(RichText::new("ctrl+enter").small().weak());
            if custom.clicked() {
                self.save_picks(now);
                ui.ctx().request_repaint();
            }
        });
    }

    /// The row `row` is changed: when an open level has it, its values are picks again.
    fn free_row(&mut self, row: Facet, now: f64) {
        let mut cuts = self.levels.cuts();
        let used = cuts.find(|(_, cut)| cut.uses(row)).map(|(depth, _)| depth);
        drop(cuts);
        if let Some(depth) = used {
            self.reopen(depth, now);
        }
    }

    /// The texts, the projects and the tags of the open levels, as chips; a click takes one out, and the
    /// rest of its level are picks again.
    fn level_values_ui(&mut self, ui: &mut egui::Ui, now: f64) {
        let mut out = None;
        for (depth, cut) in self.levels.cuts() {
            let values = [
                (By::Text, &cut.texts),
                (By::Projects, &cut.projects),
                (By::Tags, &cut.tags),
            ];
            for (by, of) in values {
                if let Some(name) = chips_ui(ui, of.of(), of.all(), by, &self.input.tags) {
                    out = Some((depth, by, name));
                }
            }
        }
        if let Some((depth, by, name)) = out {
            self.reopen(depth, now);
            self.pick(Of::Tasks, by).sel.remove(&name);
        }
    }

    /// The row of the time: the interval of the level that has one, else the picked one, else the look the
    /// page opens with. A click on the look takes it away; it is no pick.
    fn time_ui(&mut self, ui: &mut egui::Ui, axis: (u64, u64), now: f64) {
        let mut cuts = self.levels.cuts();
        let level = cuts.find(|(_, cut)| cut.uses(Facet::Time));
        let level = level.map(|(_, cut)| (cut.presets, cut.span));
        drop(cuts);
        let bare = self.levels.data().is_none() && self.filters.cut().is_empty();
        let opening = model::Presets::opening();
        let look = self.look.filter(|_| bare).map(|span| (opening, span));
        let picked = (self.filters.presets, self.filters.span);
        let was = level.or(look).unwrap_or(picked);
        let (mut presets, mut span) = was;
        time_row(ui, &mut span, &mut presets, axis, now_secs());
        // the days of a preset go on by themselves
        if presets == was.0 && (presets.any() || span == was.1) {
            return;
        }
        self.free_row(Facet::Time, now);
        if look.is_some() {
            presets = presets.without(opening);
            if !presets.any() && span == model::Span::default() {
                self.look = None;
            }
        }
        (self.filters.presets, self.filters.span) = (presets, span);
    }

    /// The switch of the theme, the symbol of the one a click switches to; the server keeps the choice
    /// with the layout.
    fn theme_ui(&mut self, ui: &mut egui::Ui) -> egui::Response {
        let other = theme::other(ui.ctx().theme());
        let hint = format!("switch to the {} theme", theme::name(other));
        let symbol = sun_or_moon(ui, other).on_hover_text(hint);
        if symbol.clicked() {
            LAYOUT.with(|out| {
                self.layout
                    .set_theme(other, &mut out.borrow_mut(), now_ms())
            });
        }
        symbol
    }

    fn panel(&mut self, ui: &mut egui::Ui) {
        ui.add_space(6.0);
        logo(ui);
        ui.add_space(2.0);
        counters_ui(ui, &self.input);
        let version = self.input.version.clone();
        ui.horizontal_wrapped(|ui| {
            self.theme_ui(ui);
            version_ui(ui, &version);
            stop_ui(ui);
        });
        account_ui(ui, &self.input);
        notify_ui(ui);
        notes_ui(ui, &version, &self.input.account);
        ui.add_space(4.0);
        self.tabs_ui(ui);
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let link = ui.link("new task");
            ui.label(RichText::new("ctrl+n").small().weak());
            let says =
                "write a draft; it starts with the project that takes the most of the screen";
            if link.on_hover_text(says).clicked() {
                self.new_task.ask();
                ui.ctx().request_repaint();
            }
            let link = ui.link("project settings");
            let says =
                "how the sessions of a project end: the branch, the push, the merge, the deploy";
            if link.on_hover_text(says).clicked() {
                self.project_settings.ask();
                ui.ctx().request_repaint();
            }
            let link = ui.link("seed a project");
            let says = "set up tf in a new place: what `tf init` does, with your choices";
            if link.on_hover_text(says).clicked() {
                self.seed_project.open();
                ui.ctx().request_repaint();
            }
        });
        self.filters_ui(ui);
        ui.separator();
        if let Some(s) = self.shown_session().cloned() {
            self.session_summary_ui(ui, &s);
            return;
        }
        if self.view == View::Tags && self.link_preview.get().is_none() {
            self.tag_ui(ui);
            return;
        }
        if self.multi.len() > 1 && !self.previewing() {
            self.multi_ui(ui);
            return;
        }
        let Some(task) = self
            .shown_details()
            .and_then(|id| self.input.nodes.iter().find(|t| t.id == id))
        else {
            ui.label("click a task to see it, its blockers and what waits for it");
            return;
        };
        if let Some(card) = task.plan.clone() {
            let task = task.clone();
            let area = egui::ScrollArea::vertical().auto_shrink([false, false]);
            let key = format!("task {}", task.id);
            memory::scroll(ui, &key, area, |ui| self.plan_card_ui(ui, &task, &card));
            return;
        }
        let (reworked, new_tags) = (task.reworked, task.new_tags.clone());
        let (id, title, tags) = (task.id, task.title.clone(), task.tags.clone());
        let projects = task.projects.clone();
        let (status, color) = task.status();
        let priority = task.priority;
        let (body, notes) = (task.body.clone(), task.notes.clone());
        let task_session = (task.session.clone(), task.resume.clone());
        let task_commits = task.commits.clone();
        let (attached, regrooms) = (task.attached, task.regroom);
        let way = progress::of_task(&self.input, task, now_secs());
        let mut click = None;
        let (mut jump, mut go, mut by_tag, mut by_project) = (None, None, None, None);
        let area = egui::ScrollArea::vertical().auto_shrink([false, false]);
        memory::scroll(ui, &format!("task {id}"), area, |ui| {
            ui.add(egui::Label::new(theme::heavy(ui, &title).heading()).wrap());
            ui.add_space(4.0);
            let skipped = self.play_button(ui, &[id]);
            self.no_play_ui(ui, &skipped);
            if self.form_asked.take() == Some(id) {
                let form = Form::new(regrooms, &title, &body);
                self.forms.insert(id, form);
            }
            if let Some(form) = self.forms.get_mut(&id) {
                if form.ui(ui, id, &self.input.models) {
                    self.forms.remove(&id);
                }
            }
            self.session_id_ui(ui, &task_session.0, &task_session.1);
            self.commits_ui(ui, &task_commits);
            click = self.progress_ui(ui, &way);
            // the session that has it: a click focuses it, and its next step is here too
            let session = attached.and_then(|id| self.session(id));
            if let Some(s) = session {
                let name = model::session_name(&self.input, s);
                let hint = "the session of this task: a click focuses it";
                let text = RichText::new(format!("session · {name}")).small();
                // the stages above name it already
                let named = way.iter().flat_map(|l| &l.sessions).any(|x| x.id == s.id);
                if !named && ui.link(text).on_hover_text(hint).clicked() {
                    go = Some(s.id);
                }
                if let Some(started) = s.agent.as_ref().filter(|_| s.ended.is_none()) {
                    self.started_ui(ui, started);
                }
                // a task that names a session itself has its row already
                if task_session.0.is_empty() {
                    self.session_id_ui(ui, &s.claude, &s.resume);
                }
                self.next_ui(ui, s, "task", Some(id));
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let text = |t: String, c: Color32| RichText::new(t).color(c).monospace();
                ui.label(text(format!("{id}  {status}"), color));
                if let Some(p) = priority {
                    ui.add_space(8.0);
                    let chip = chip(p.name(), p.color()).sense(egui::Sense::hover());
                    ui.add(chip).on_hover_text("the priority");
                }
            });
            if reworked {
                let groomed = session.is_some_and(|s| !s.groomings.is_empty());
                let text = match groomed {
                    true => "as it was groomed: `tf.md` gets it when you accept it",
                    false => "a draft as the plan reworks it: `tf.md` gets it at the approval",
                };
                ui.add(egui::Label::new(RichText::new(text).small().weak()).wrap());
            }
            // the tags and the paths are chips, as on the card: a click on one makes it the
            // only tag, or the only project, of the search
            if !tags.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    for tag in &tags {
                        let mean = model::tag_hint(&self.input.tags, tag);
                        let hint = format!("{mean}\n\nsearch by this tag only");
                        let hint = hint.trim_start();
                        let chip = match new_tags.contains(tag) {
                            true => new_chip(ui, tag, theme::tag(tag)),
                            false => ui.add(chip(tag, theme::tag(tag))),
                        };
                        if chip.on_hover_text(hint).clicked() {
                            by_tag = Some(tag.clone());
                        }
                    }
                });
            }
            if !projects.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    for project in &projects {
                        let hint = "search by this project only";
                        let chip = chip(project, theme::project(project));
                        if ui.add(chip).on_hover_text(hint).clicked() {
                            by_project = Some(project.clone());
                        }
                    }
                });
            }
            let (edges, causes) = (&self.input.edges, &self.input.causes);
            for (heading, links, from_to, always) in [
                ("blocked by", edges, false, true),
                ("blocks", edges, true, true),
                ("caused by", causes, false, false),
                ("caused", causes, true, false),
            ] {
                let ids: Vec<u64> = links
                    .iter()
                    .filter_map(|(a, b)| {
                        if from_to {
                            (*a == id).then_some(*b)
                        } else {
                            (*b == id).then_some(*a)
                        }
                    })
                    .collect();
                if ids.is_empty() && !always {
                    continue;
                }
                ui.add_space(8.0);
                ui.label(theme::heavy(ui, heading));
                if ids.is_empty() {
                    ui.label("none");
                }
                for other in ids {
                    if let Some(t) = self.input.nodes.iter().find(|t| t.id == other) {
                        let text = RichText::new(format!("{}  {}", t.name(), t.title));
                        let word = Some(state_word(t));
                        if self.task_link(ui, word, text, other, false).clicked() {
                            jump = Some(other);
                        }
                    }
                }
            }
            // the text of the task comes after the links
            ui.add_space(8.0);
            ui.separator();
            let (text, images) = model::images(&body);
            self.markdown
                .show(ui, (&self.input, self.updates), &self.links, &text);
            images_ui(ui, id, &images);
            for (i, n) in notes.iter().enumerate() {
                let who = if n.k == "C" { "C  owner" } else { "A  agent" };
                let first = n.text.lines().next().unwrap_or("");
                let first: String = first.chars().take(48).collect();
                ui.add_space(4.0);
                let key = format!("note {id} {i}");
                memory::fold(ui, &key, format!("{who}: {first}"), false, |ui| {
                    let (text, images) = model::images(&n.text);
                    self.markdown
                        .show(ui, (&self.input, self.updates), &self.links, &text);
                    images_ui(ui, id, &images);
                });
            }
        });
        self.progress_click(ui, click);
        // a click on a task it is linked to focuses it
        if let Some(id) = jump {
            self.focus_on(id, ui.input(|i| i.time));
        }
        if let Some(id) = go {
            self.focus_session(id, ui.input(|i| i.time));
        }
        if let Some(tag) = by_tag {
            self.filter_by_tag(tag, ui.input(|i| i.time));
        }
        if let Some(project) = by_project {
            self.filter_by_project(project, ui.input(|i| i.time));
        }
    }
}

impl App {
    /// The play button (`plan`): asks the agent of the project of the tasks to pick them and plan them (a
    /// click over several projects goes to the agent of each). It plays the tasks the ui lets a
    /// play take: the open ones that no agent has. Of a multiselect it plays those and says how
    /// many. When it can play none there is no button. Returns the lines of the tasks it does not take, each with the
    /// reason: the caller writes them under the button (`no_play_ui`).
    fn play_button(&self, ui: &mut egui::Ui, ids: &[u64]) -> Vec<String> {
        let play = model::play_does(&self.input, ids);
        if !play.can {
            ui.horizontal_wrapped(|ui| {
                self.groom_button(ui, ids);
                self.form_button(ui, ids);
            });
            return play.skipped;
        }
        let text = match (ids.len(), play.ids.len()) {
            (1, _) => "plan".to_string(),
            (all, taken) if taken == all => format!("plan {all} tasks"),
            (all, taken) => format!("plan {taken} of {all} tasks"),
        };
        // the hint says what the click does: who plans it, in each project, and what it leaves
        let hint = [play.lines.clone(), play.skipped.clone()]
            .concat()
            .join("\n");
        let id = ui.scope_id().with(("play list", ids));
        ui.horizontal_wrapped(|ui| {
            let button = ui.button(text).on_hover_text(&hint);
            let list = pop_list(&button, id, |ui| {
                let picked = self.play_list_ui(ui, &play);
                if picked.is_some() {
                    ui.close();
                }
                picked
            });
            if button.clicked() && list.is_some() {
                GROOM.with(|g| *g.borrow_mut() = Some(play.ids.clone()));
            }
            if let Some((model, on)) = list.flatten() {
                PLAY.with(|p| *p.borrow_mut() = Some((play.ids.clone(), model, on)));
            }
            self.groom_button(ui, ids);
            self.form_button(ui, ids);
        });
        let (picked, why) = &self.play_refused;
        if !why.is_empty() && picked.iter().eq(ids.iter().collect::<BTreeSet<_>>()) {
            self.line(ui, why, |t| t.small().color(colors().warn));
        }
        play.skipped
    }

    /// The button `groom` for the tasks that may be groomed, the drafts and the backlog: a click opens the
    /// list of the models over the page (`groom_list_ui`). With none there is no button.
    fn groom_button(&self, ui: &mut egui::Ui, ids: &[u64]) {
        let may = model::groomable(&self.input, ids);
        let text = match (ids.len(), may.len()) {
            (_, 0) => return,
            (1, _) => "groom".to_string(),
            (all, some) if all == some => format!("groom {all} tasks"),
            (all, some) => format!("groom {some} of {all} tasks"),
        };
        let hint =
            "a model writes the task clearly and finds its tags and links, with what was done \
                    since: you pick the model, see the result, correct it and accept it";
        let id = ui.scope_id().with(("groom list", ids));
        let button = ui.button(text).on_hover_text(hint);
        pop_list(&button, id, |ui| self.groom_list_ui(ui, &may));
    }

    /// The button beside `groom` for one task that nobody has: `edit` for a draft or a task of the backlog,
    /// `regroom` for an open one. A click opens the form (`Form`) in the details; while it is there there is no
    /// button.
    fn form_button(&self, ui: &mut egui::Ui, ids: &[u64]) {
        let [id] = ids else { return };
        let task = self.input.nodes.iter().find(|t| t.id == *id && t.groom);
        let Some(task) = task.filter(|_| !self.forms.contains_key(id)) else {
            return;
        };
        let (name, hint) = match task.regroom {
            true => (
                "regroom",
                "say what to change or to improve, and a model writes the task anew: you see the result, \
                 correct it and accept it",
            ),
            false => ("edit", "change the title and the description yourself"),
        };
        if ui.button(name).on_hover_text(hint).clicked() {
            self.form_asked.set(Some(*id));
            ui.ctx().request_repaint();
        }
    }

    /// The models for the grooming of the tasks `may`: a click on one starts it, in one session for all of them,
    /// and closes the list. The pick is not kept.
    fn groom_list_ui(&self, ui: &mut egui::Ui, may: &[u64]) {
        let text = RichText::new("groom with").small().color(colors().muted);
        ui.label(text);
        if let Some(model) = model_list_ui(ui, &self.input.models, true, None) {
            let ids: Vec<String> = may.iter().map(u64::to_string).collect();
            Self::groom_say(format!("grooming?model={model}"), ids.join(" "));
            ui.close();
        }
    }

    fn groom_say(path: String, body: String) {
        GROOMING.with(|g| g.borrow_mut().push((path, body)));
    }

    /// The grooming of a task on the card of its session: how far it is, in one line of a fixed height. The result,
    /// the questions and the buttons are in the view of the session, which a click on the card opens.
    fn groom_line(&self, ui: &mut egui::Ui, s: &model::Session, g: &model::Grooming) {
        use model::GroomState::*;
        let (look, text) = match g.state {
            Runs => {
                let named = self.input.models.iter().find(|m| m.id == g.model);
                let name = named.map_or(String::new(), |m| format!(" · {}", m.name));
                (model::How::Now, format!("groom{name}"))
            }
            Ready => {
                let (left, all) = self.asked_of(s.id, g.id);
                let text = match (left, all) {
                    (0, _) => "groom · ready: open it to accept".to_string(),
                    (1, 1) => "groom · 1 question awaits your answer".to_string(),
                    _ => format!("groom · {left} of {all} questions await your answer"),
                };
                (model::How::Waits, text)
            }
            Writing => (model::How::Now, "groom · is written to tf.md".into()),
            Failed => (model::How::Failed, format!("groom · failed: {}", g.failed)),
        };
        ui.horizontal(|ui| {
            progress::sign(ui, look, 14.0);
            let color = model::Phase::Grooming.color();
            let text = theme::heavy(ui, &text).color(color);
            ui.add(egui::Label::new(text).truncate());
        });
    }

    /// The questions of the grooming of the task `id` in the plan of the session `session`.
    fn groom_asks(&self, session: u64, id: u64) -> impl Iterator<Item = &model::PlanQuestion> {
        // the server names the task in front of them
        let name = format!("{id}: ");
        let plan = self
            .input
            .plans
            .iter()
            .filter(move |p| p.session == session);
        let all = plan.flat_map(|p| &p.questions);
        all.filter(move |q| q.text.starts_with(&name))
    }

    /// How many of these questions have no answer yet, and how many there are.
    fn asked_of(&self, session: u64, id: u64) -> (usize, usize) {
        let open = |q: &&model::PlanQuestion| q.answer.is_empty();
        let left = self.groom_asks(session, id).filter(open).count();
        (left, self.groom_asks(session, id).count())
    }

    /// The grooming of a task in the view of its session or of the task: what the model makes of it while it
    /// writes, then the result, which the owner corrects and accepts, sends back or drops. Nothing of it is in
    /// `tf.md` before that. The buttons are there from the first frame on and stand over all that comes and grows.
    fn groom_ui(&self, ui: &mut egui::Ui, s: &model::Session, g: &model::Grooming, place: &str) {
        use model::GroomState::*;
        let muted = colors().muted;
        let small =
            |ui: &mut egui::Ui, text: &str, color| self.line(ui, text, |t| t.small().color(color));
        let say = |what: &str, body: String| {
            Self::groom_say(format!("grooming/{}/{}/{what}", s.id, g.id), body);
        };
        let named = self.input.models.iter().find(|m| m.id == g.model);
        let (look, more) = match (g.state, named) {
            (Runs, Some(m)) => (model::How::Now, format!(" · {}", m.name)),
            (Runs, None) => (model::How::Now, String::new()),
            (Ready, _) => (model::How::Waits, String::new()),
            (Writing, _) => (model::How::Now, " · is written to tf.md".into()),
            (Failed, _) => (model::How::Failed, String::new()),
        };
        // the task of the view has this sign in its progress already
        if place != "task" || !more.is_empty() {
            ui.horizontal(|ui| {
                progress::sign(ui, look, 14.0);
                let color = model::Phase::Grooming.color();
                ui.label(theme::heavy(ui, format!("groom{more}")).color(color));
            });
        }
        // with others beside it the result says whose it is
        if s.groomings.len() > 1 && place != "task" {
            let task = self.input.nodes.iter().find(|t| t.id == g.id);
            let name = task.map_or(String::new(), |t| t.title.clone());
            small(ui, &format!("{}  {name}", g.id), muted);
        }
        let ready = g.state == Ready;
        let still = matches!(g.state, Ready | Failed);
        let words_id = egui::Id::unique(("groom again", place, g.id));
        let words = ui.add_enabled_ui(still, |ui| kept_input(ui, words_id, "what to change", "").0);
        let words = words.inner;
        // the buttons send what is typed below them: they are drawn last, in the room they have here
        let rows = if g.backlog { 4.0 } else { 1.0 };
        let line = ui.spacing().interact_size.y;
        let gap = ui.spacing().item_spacing.y;
        let size = egui::vec2(ui.available_width(), rows * line + (rows - 1.0) * gap);
        let (buttons, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        // the model of the next try: the one of this try until the owner picks another
        let id = egui::Id::unique(("groomed", place, g.id, s.at, g.n));
        let mut picked = ui.data(|d| d.get_temp(id.with("model")));
        let picked = picked.get_or_insert_with(|| g.model.clone());
        ui.add_enabled_ui(still, |ui| {
            groom_model_row(ui, &self.input.models, picked);
        });
        ui.data_mut(|d| d.insert_temp(id.with("model"), picked.clone()));
        let refused = self.groom_refused.as_ref().filter(|r| r.0 == g.id);
        let why = refused.map_or(&g.failed, |r| &r.1);
        if !why.is_empty() {
            small(ui, why, colors().warn);
        }
        self.asks_ui(ui, s.id, self.groom_asks(s.id, g.id), place);
        // the result as it stands with what the owner typed, and whether that differs from what the server has
        let mut result = None;
        let plan = self.input.plans.iter().find(|p| p.session == s.id);
        if let Some(d) = plan.and_then(|p| p.drafts.iter().find(|d| d.id == g.id)) {
            // the texts belong to this result: another one starts with its own, also after a restart of the
            // server, which counts from the start again
            let mut now = d.clone();
            let mut left = false;
            if ready {
                let typed = ui.data(|x| x.get_temp::<String>(id.with("title")));
                title_count(ui, "title", typed.as_ref().unwrap_or(&d.title));
                let (title, a) = kept_input(ui, id.with("title"), "title", &d.title);
                let (desc, b) = kept_text(ui, id.with("text"), "description", &d.desc);
                (now.title, now.desc) = (title, desc);
                left = a.lost_focus() || b.lost_focus();
            }
            if ready {
                Self::groomed_kind(ui, &mut now, g.fits);
            } else if now.kind != model::Kind::Task {
                let color = now.kind.color().unwrap_or(muted);
                small(ui, &format!("type: {}", now.kind.name()), color);
            }
            let turned = now.kind != d.kind;
            let dropped = self.groomed_links(ui, &mut now, ready);
            let edited = now.body() != d.body();
            if dropped || turned || left && edited {
                say("edit", now.body());
            }
            if ready {
                self.groomed_words(ui, s, g);
                result = Some((now, edited));
            }
        }
        ui.add_space(4.0);
        // what is typed and not sent yet goes first
        let accept = |to: &str| {
            let Some((now, edited)) = &result else { return };
            if *edited {
                say("edit", now.body());
            }
            say("accept", to.into());
        };
        let (open, all) = self.asked_of(s.id, g.id);
        let answered = all > open;
        // with something to send the way on is the model, else the result is good as it is
        let sends = answered || !words.trim().is_empty();
        let place = egui::UiBuilder::new()
            .id_salt(("groom buttons", place, g.id))
            .max_rect(buttons);
        // a child of its own: a scope would put what comes after the form back under the buttons
        let mut part = ui.new_child(place);
        part.scope(|ui| {
            if g.backlog {
                let choices = [
                    (
                        "keep in backlog",
                        "backlog",
                        "keep",
                        "write the new text, with your answers under it, and leave it there",
                    ),
                    (
                        "move to todo",
                        "todo",
                        "todo",
                        "write the new text, with your answers under it, and make it a todo",
                    ),
                    (
                        "rip",
                        "rip",
                        "rip",
                        "write the new text, with your answers under it, and close it: it is not needed",
                    ),
                ];
                // a row for each: the bar may be narrow
                for (name, to, verdict, hint) in choices {
                    let clicked = ui.add_enabled_ui(result.is_some(), |ui| {
                        Self::offer(ui, name, hint, g.verdict == verdict)
                    });
                    if clicked.inner {
                        accept(to);
                    }
                }
            }
            let again = |ui: &mut egui::Ui| {
                let hint = "the model does it again, with your words, your answers and what it said";
                let name = match answered {
                    true => "groom again with the answers",
                    false => "groom again",
                };
                let b = way_on(name, still && sends, colors().green);
                if ui.add_enabled(still, b).on_hover_text(hint).clicked() {
                    if let Some((now, true)) = &result {
                        say("edit", now.body());
                    }
                    say(&format!("again?model={picked}"), words.trim().to_string());
                    ui.data_mut(|d| d.remove_temp::<String>(words_id));
                }
            };
            let as_is = |ui: &mut egui::Ui| {
                // the ones of the backlog are over the row
                if g.backlog {
                    return;
                }
                let what = match g.todo {
                    true => "write it to tf.md: the task stays a todo",
                    false => "write it to tf.md: the draft becomes a todo",
                };
                let hint = format!(
                    "{what}, with your answers under its text. It is not groomed again, and what you typed in \
                     `what to change` is not used"
                );
                let first = result.is_some() && !sends;
                let b = way_on("accept as is", first, colors().green);
                if ui.add_enabled(result.is_some(), b).on_hover_text(hint).clicked() {
                    accept("todo");
                }
            };
            ui.horizontal(|ui| {
                // the way on is the first one
                if sends {
                    again(ui);
                    as_is(ui);
                } else {
                    as_is(ui);
                    again(ui);
                }
                let hint = "drop the result: the task stays as it is";
                let b = ui.add_enabled(g.state != Writing, egui::Button::new("discard"));
                if b.on_hover_text(hint).clicked() {
                    say("discard", String::new());
                }
            });
        });
    }

    /// The type a groomed task gets: the one it has, until a click takes another. The one the model says fits,
    /// `fits`, is only named and dashed.
    fn groomed_kind(ui: &mut egui::Ui, d: &mut model::Rework, fits: Option<model::Kind>) {
        let fits = fits.filter(|k| *k != d.kind);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("type").small().color(colors().muted));
            let now = d.kind;
            for kind in [model::Kind::Task, model::Kind::Bug, model::Kind::Question] {
                let color = kind.color().unwrap_or(colors().green);
                let r = if kind == now {
                    ui.add(chip(kind.name(), color))
                } else if fits == Some(kind) {
                    new_chip(ui, kind.name(), color)
                } else {
                    ui.add(plain_chip(kind.name()))
                };
                let hint = "the type it is written with: a click changes it";
                if r.on_hover_text(hint).clicked() {
                    d.kind = kind;
                }
            }
            if let Some(kind) = fits {
                let text = format!("suggested: {}", kind.name());
                ui.label(RichText::new(text).small().color(colors().orange));
            }
        });
    }

    /// The tags and the links a grooming adds, as dashed chips; a click on one drops it from `d` when
    /// `drops`. True when one was dropped.
    fn groomed_links(&self, ui: &mut egui::Ui, d: &mut model::Rework, drops: bool) -> bool {
        let name = |id: &str| {
            let task = self.input.nodes.iter().find(|t| t.id.to_string() == *id);
            let title = task.map_or("", |t| t.title.as_str());
            let short: String = title.chars().take(28).collect();
            let more = if title.chars().count() > 28 {
                "…"
            } else {
                ""
            };
            format!("{id} {short}{more}")
        };
        let mut dropped = false;
        for (heading, all) in [
            ("tags", &mut d.tags),
            ("blocked by", &mut d.after),
            ("blocks", &mut d.before),
            ("caused by", &mut d.cause),
        ] {
            let mut gone = None;
            ui.horizontal_wrapped(|ui| {
                // an empty one has its row too: what comes in it moves nothing
                ui.set_min_height(ui.spacing().interact_size.y);
                ui.label(RichText::new(heading).small().color(colors().muted));
                if all.is_empty() {
                    ui.label(RichText::new("none").small().weak());
                }
                for (i, v) in all.iter().enumerate() {
                    let (text, color) = match heading {
                        "tags" => (v.clone(), theme::tag(v)),
                        _ => (name(v), colors().wire),
                    };
                    let text = if drops { format!("{text} ×") } else { text };
                    let chip = new_chip(ui, &text, color);
                    if let Some(id) = v.parse().ok().filter(|_| heading != "tags") {
                        refs::hover_card(&chip, &self.input, id);
                    }
                    if drops && chip.on_hover_text("a click drops it").clicked() {
                        gone = Some(i);
                    }
                }
            });
            if let Some(i) = gone {
                all.remove(i);
                dropped = true;
            }
        }
        dropped
    }

    /// What the model says beside the result: why, and the model for the planning.
    fn groomed_words(&self, ui: &mut egui::Ui, s: &model::Session, g: &model::Grooming) {
        let line = |ui: &mut egui::Ui, text: String, color| {
            self.line(ui, &text, |t| t.small().color(color));
        };
        if !g.why.is_empty() {
            line(ui, g.why.clone(), colors().text);
        }
        let named = |a: &model::Advice| {
            let m = self.input.models.iter().find(|m| m.id == a.model)?;
            let name = &m.name;
            Some(format!(
                "recommended for the planning: {name} · {} · {}",
                a.size, a.why
            ))
        };
        if let Some(text) = s.advice.as_ref().and_then(named) {
            line(ui, text, colors().green);
        }
        Self::look_ui(ui, s.looks, "looking for a model for the planning...", "");
    }

    /// That a small model looks for a recommendation (`what`), or why it has none.
    fn look_ui(ui: &mut egui::Ui, looks: bool, what: &str, failed: &str) {
        let text = match (looks, failed) {
            (true, _) => what.to_string(),
            (_, "") => return,
            (_, why) => format!("no recommendation: {why}"),
        };
        let text = RichText::new(text).small().color(colors().muted);
        ui.add(egui::Label::new(text).wrap());
    }

    /// The model that is recommended and why, or `what` while the ui looks for it (`looks`): one line, which is
    /// there before it says anything, so that nothing moves when it does. The hover has all of it.
    fn advice_ui(
        &self,
        ui: &mut egui::Ui,
        advice: Option<&model::Advice>,
        looks: bool,
        what: &str,
    ) {
        let named = |a: &model::Advice| self.input.models.iter().find(|m| m.id == a.model);
        let mut text = egui::text::LayoutJob::default();
        let mut add = |part: &str, color| {
            let font = egui::TextStyle::Small.resolve(ui.style());
            text.append(part, 0.0, egui::TextFormat::simple(font, color));
        };
        match advice.and_then(|a| Some((a, named(a)?))) {
            Some((a, m)) => {
                add(&format!("recommended: {}", m.name), colors().green);
                add(&format!(" · {} · {}", a.size, a.why), colors().muted);
            }
            None if looks => add(what, colors().muted),
            None => add(" ", colors().muted),
        }
        // the label shows the whole text on hover when it does not fit
        ui.add(egui::Label::new(text).truncate());
    }

    /// The models an agent may run with, for the choice `key`: the default is selected until the owner picks
    /// another one, which stays for this choice. `advice` marks a model (`advice_ui` says why) and selects none. `own` is a first choice that is no model of the list:
    /// the terminal that goes on with its own. Returns the id of the selected one, empty for `own`. A click on
    /// the picked one takes the pick back.
    fn models_ui(
        &self,
        ui: &mut egui::Ui,
        key: impl std::hash::Hash + std::fmt::Debug,
        own: Option<&str>,
        advice: Option<&model::Advice>,
    ) -> String {
        let models = &self.input.models;
        let Some(default) = models.first() else {
            return String::new();
        };
        let id = Self::model_id(key);
        let first = || own.map_or(default.id.clone(), |_| String::new());
        let was = ui.data(|d| d.get_temp::<String>(id));
        let was = was.filter(|w| own.is_some() || !w.is_empty());
        let mut pick = was;
        let picked = pick.clone().unwrap_or_else(first);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("model").small().color(colors().muted));
            if let Some(own) = own {
                let hint = "the agent in the terminal goes on, with the model it runs with";
                let b = theme::choice(ui, picked.is_empty(), own);
                if b.on_hover_text(hint).clicked() {
                    pick = None;
                }
            }
            for m in models {
                let hint = model_hint(m);
                // the recommended one has the colour of the line that says why
                let name = match advice.is_some_and(|a| a.model == m.id) && picked != m.id {
                    true => RichText::new(&m.name).color(colors().green),
                    false => RichText::new(&m.name),
                };
                let b = theme::choice(ui, picked == m.id, name);
                if b.on_hover_text(hint).clicked() {
                    pick = Some(m.id.clone()).filter(|m| pick.as_ref() != Some(m));
                }
            }
        });
        ui.data_mut(|d| {
            d.remove_temp::<String>(id);
            if let Some(p) = &pick {
                d.insert_temp(id, p.clone());
            }
        });
        pick.unwrap_or_else(first)
    }

    fn model_id(key: impl std::hash::Hash + std::fmt::Debug) -> egui::Id {
        egui::Id::unique(("model", key))
    }

    /// A choice of a list; the recommended one says so. True when it was clicked.
    fn offer(ui: &mut egui::Ui, name: &str, hint: &str, first: bool) -> bool {
        // the colour alone: a strong text may have another width
        let text = match first {
            true => RichText::new(name).color(colors().green),
            false => RichText::new(name),
        };
        let row = ui.horizontal_wrapped(|ui| {
            let clicked = ui.button(text).on_hover_text(hint).clicked();
            if first {
                ui.label(RichText::new("recommended").small().color(colors().green));
            }
            clicked
        });
        row.inner
    }

    /// The models for the planning of the tasks of `play`: a click on one starts it in the background, in a new session
    /// in each project, or in the one that has all the tasks. The recommended one says so, and why. Returns the clicked
    /// one, and whether it goes on in the conversation of that session.
    fn play_list_ui(&self, ui: &mut egui::Ui, play: &model::Play) -> Option<(String, bool)> {
        let mut on = false;
        // the choice is about one conversation
        let has = play
            .on
            .and_then(|(id, open)| Some((self.session(id)?, open)));
        if let Some((s, _)) = has.filter(|(s, _)| s.takes) {
            // a task that came up in the talk after its end was in no stage yet: its conversation knows it best
            let of = self.input.nodes.iter().filter(|t| play.ids.contains(&t.id));
            let been = s.ended.is_some() && s.progress.is_some();
            let talked = been && of.clone().all(|t| t.progress.is_empty());
            on = Self::way_ui(ui, s, talked);
        }
        let text = match (has.filter(|_| on), play.new) {
            (Some((_, 1)), _) => "plan in the same session with".to_string(),
            (Some((_, n)), _) => format!("plan its {n} open tasks in the same session with"),
            (None, 1) => "plan in a new session with".to_string(),
            (None, n) => format!("plan in {n} new sessions, one in each project, with"),
        };
        let text = RichText::new(text).small().color(colors().muted);
        ui.add(egui::Label::new(text).wrap());
        let mut ids = play.ids.clone();
        ids.sort();
        let look = self.input.grooms.iter().find(|g| g.ids == ids);
        let advice = look.and_then(|g| g.advice.as_ref());
        let picked = model_list_ui(ui, &self.input.models, false, advice);
        if let Some(g) = look {
            Self::look_ui(ui, g.looks, "looking at the task...", &g.failed);
            for line in &g.guess {
                let text = format!("a first guess: {line}");
                self.line(ui, &text, |t| t.small().color(colors().muted));
            }
        }
        picked.map(|model| (model, on))
    }

    /// The tasks a play does not take, a small line for each, with the reason.
    fn no_play_ui(&self, ui: &mut egui::Ui, skipped: &[String]) {
        for line in skipped {
            self.line(ui, line, |t| t.small().color(colors().muted));
        }
    }

    /// The details of a multiselect: the picked tasks and one play button for all of them.
    fn multi_ui(&mut self, ui: &mut egui::Ui) {
        let ids: Vec<u64> = self.multi.iter().copied().collect();
        ui.label(theme::heavy(ui, format!("{} tasks picked", ids.len())));
        let skipped = self.play_button(ui, &ids);
        self.no_play_ui(ui, &skipped);
        ui.add_space(8.0);
        let mut jump = None;
        let area = egui::ScrollArea::vertical().auto_shrink([false, false]);
        memory::scroll(ui, "picked", area, |ui| {
            for t in self.input.nodes.iter().filter(|t| ids.contains(&t.id)) {
                let text = RichText::new(format!("{}  {}", t.name(), t.title));
                if self
                    .task_link(ui, Some(state_word(t)), text, t.id, false)
                    .clicked()
                {
                    jump = Some(t.id);
                }
            }
        });
        // a click on a picked task focuses it, which ends the multiselect
        if let Some(id) = jump {
            self.focus_on(id, ui.input(|i| i.time));
        }
    }
}

/// The tab `tags`.
impl App {
    /// The node of a tag named by its project and its name, while it is drawn.
    fn tag(&self, of: &Option<(String, String)>) -> Option<&tags::Node> {
        let (root, name) = of.as_ref()?;
        self.tag_view.tags.find(root, name)
    }

    /// Builds the graph of the tags again when the tasks, a filter or the geometry changed.
    fn build_tags(&mut self) {
        self.count_levels();
        let changes = self.levels.changes;
        let key = (
            self.updates,
            self.filters.cut(),
            changes,
            self.settings.clone(),
        );
        if self.tag_view.built_for.as_ref() == Some(&key) {
            return;
        }
        let built = tags::build(&self.input, &self.filtered());
        let s = &self.settings;
        let step = (s.card_w + s.level_gap, s.card_h + s.row_gap);
        let (at, areas) = built.places((s.card_w, s.card_h), step, self.gaps());
        let mut graph = TaskGraph::new();
        for n in &built.nodes {
            let label = format!("{}\n{}", n.tasks(), n.name);
            let i = graph.add_node_with_label(model::Payload(n.id), label);
            if let (Some(node), Some(&(x, y))) = (graph.node_mut(i), at.get(&n.id)) {
                node.set_location(egui::pos2(x, y));
            }
        }
        let v = &mut self.tag_view;
        v.areas = areas
            .into_iter()
            .map(|(root, e)| {
                let (x, y) = (e.along, e.across);
                (root, egui::Rect::from_x_y_ranges(x.0..=x.1, y.0..=y.1))
            })
            .collect();
        (v.tags, v.graph, v.built_for) = (built, graph, Some(key));
        self.wires_for = None;
    }

    /// Colours the cards of the tags: a selected one keeps itself and the ones it is joined to lit.
    fn paint_tags(&mut self) {
        let picked = self.tag(&self.tag_view.selected).map(|n| n.id);
        let lit = picked.map(|id| self.tag_view.tags.near(id));
        let v = &mut self.tag_view;
        for n in &v.tags.nodes {
            let index = v.graph.nodes_iter().find(|(_, g)| g.payload().0 == n.id);
            let Some(index) = index.map(|(i, _)| i) else {
                continue;
            };
            let faded = lit.as_ref().is_some_and(|l| !l.contains(&n.id));
            let color = theme::tag(&n.name);
            if let Some(node) = v.graph.node_mut(index) {
                node.set_color(if faded {
                    color.gamma_multiply(0.25)
                } else {
                    color
                });
                node.set_selected(picked == Some(n.id));
            }
        }
    }

    /// The graph of the tags in the middle of the page.
    fn tags_canvas(&mut self, ui: &mut egui::Ui) {
        self.paint_tags();
        let corner = ui.max_rect().left_top();
        self.hold_picture(ui, corner);
        let restore = std::mem::take(&mut self.restore_frame);
        if restore {
            self.put_frame(ui, corner);
        }
        self.wheel_zoom(ui);
        if self.settings.project_areas {
            for (root, bounds) in &self.tag_view.areas {
                let (color, at) = (theme::project(root), egui::Align2::LEFT_TOP);
                self.draw_area(ui, ui.max_rect(), *bounds, root, color, at);
            }
        }
        let out = show_graph(ui, &mut self.tag_view.graph);
        let rect = out.response.rect;
        if restore {
            // as for the tasks: the library fits the view in its very first frame
            self.put_frame(ui, corner);
            ui.ctx().request_repaint();
        }
        if self.fit {
            self.fit_moved(ui, rect);
        }
        if self.fit_once > 0 {
            self.fit_once -= 1;
            ui.ctx().request_repaint();
            let only = if self.fit_all { None } else { self.fit_ids() };
            self.fit_view(ui, rect, only.as_ref());
        }
        self.keep_layout(ui, corner);
        self.bar_toggles(ui.ctx(), rect);
        self.layers_ui(ui.ctx(), rect);
        self.notice_ui(ui.ctx(), rect);
        self.route();
        let meta = MetadataFrame::new(None).load(ui);
        self.draw_wires(ui, rect, &meta);
        let v = &mut self.tag_view;
        let name = |id: u64| v.tags.node(id).map(|n| (n.root.clone(), n.name.clone()));
        let hover = v.graph.hovered_node().and_then(|i| v.graph.node(i));
        let hover = hover.and_then(|n| name(n.payload().0));
        let clicked = out.changes.iter().find_map(|c| match c {
            GraphChange::NodeClicked { node } => v.graph.node(*node).map(|n| n.payload().0),
            _ => None,
        });
        let clicked = clicked.and_then(name);
        if clicked.is_some() || (out.response.clicked() && hover.is_none()) {
            v.selected = clicked;
            // the summary of a session leaves the right bar
            self.session_focus = None;
            if hover.is_none() {
                self.go_base(ui.input(|i| i.time));
            }
            ui.ctx().request_repaint();
        }
        if self.tag_view.hover != hover {
            self.tag_view.hover = hover;
            ui.ctx().request_repaint();
        }
    }

    /// The tag whose card the right bar has: the one under the pointer, else the selected one.
    fn shown_tag(&self) -> Option<&tags::Node> {
        let v = &self.tag_view;
        self.tag(&v.hover).or_else(|| self.tag(&v.selected))
    }

    /// The card of a tag in the right bar: its name, the number of its tasks and what it means.
    fn tag_ui(&self, ui: &mut egui::Ui) {
        let Some(tag) = self.shown_tag() else {
            ui.label("click a tag to see what it means");
            return;
        };
        let area = egui::ScrollArea::vertical().auto_shrink([false, false]);
        memory::scroll(ui, &format!("tag {} {}", tag.root, tag.name), area, |ui| {
            ui.add(egui::Label::new(theme::heavy(ui, &tag.name).heading()).wrap());
            ui.add_space(4.0);
            let color = theme::tag(&tag.name);
            ui.label(RichText::new(tag.tasks()).color(color).monospace());
            ui.label(RichText::new(&tag.root).color(theme::project(&tag.root)));
            ui.add_space(8.0);
            ui.separator();
            match model::meaning(&self.input.tags, &tag.root, &tag.name) {
                Some(text) => ui.add(egui::Label::new(text).wrap()),
                None => ui.label(RichText::new("no description").weak()),
            };
        });
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        self.take_messages();
        theme::follow(ui, self.layout.theme.unwrap_or(theme::DEFAULT));
        // the bars name the hovered link again in this frame, before the cards are painted
        self.links.hover.set(None);
        self.link_preview.set(None);
        self.session_hover.set(None);
        PREVIEW.with(|p| p.take());
        let window = self.new_task.is_open()
            || self.project_settings.is_open()
            || self.seed_project.is_open();
        let writes = ui.ctx().egui_wants_keyboard_input() || window;
        let searches = self.overlay.is_some();
        if let Some(look) = &mut self.look {
            *look = model::Presets::opening().span(now_secs());
        }
        TYPING.with(|t| t.set(writes));
        self.new_task_ui(ui.ctx());
        // `[` and `]` hide the bars, when no text field has the keyboard
        if !ui.ctx().egui_wants_keyboard_input() {
            if ui.input(|i| i.key_pressed(egui::Key::OpenBracket)) {
                self.left_open = !self.left_open;
            }
            if ui.input(|i| i.key_pressed(egui::Key::CloseBracket)) {
                self.right_open = !self.right_open;
            }
        }
        let mut open = (self.left_open, self.right_open);
        let left = Self::sessions_bar(ui, &mut open.0, |ui| {
            let area = egui::ScrollArea::vertical();
            memory::scroll(ui, "sessions", area, |ui| self.sessions_ui(ui));
        });
        let right = Self::details_bar(ui, &mut open.1, |ui| self.panel(ui));
        (self.left_open, self.right_open) = open;
        self.overlay_ui(ui.ctx(), left, right);
        if let Some(id) = self.links.click.take() {
            self.focus_on(id, ui.input(|i| i.time));
        }
        let meta = MetadataFrame::new(None).load(ui);
        self.eye = Some(Frame {
            zoom: meta.zoom,
            pan: meta.pan,
        });
        // esc closes an open menu, and no level with it
        if !writes && !searches && self.menu.is_none() && self.naming.is_none() {
            self.level_keys(ui.ctx());
        }
        self.drop_picks();
        if let Some(left) = self.settle(ui.input(|i| i.time)) {
            let left = std::time::Duration::from_secs_f64(left);
            ui.ctx().request_repaint_after(left);
        }
        // a level may have taken the filters
        self.drop_picks();
        self.keep_bases();
        let seen = Some(self.seen());
        SEEN.with(|s| *s.borrow_mut() = seen);
        let shown = self.shown_session().filter(|s| s.log > 0);
        LOG.with(|l| l.set(shown.map(|s| (s.id, s.log))));
        // the closed tasks come from the server only when it is asked for them
        // typing changes the graph only when the set of the drawn tasks changes
        let want = self.shown_ids();
        // a filter, a search and a replay change the drawn set in place when the graph holds
        // cards: the cards that stay keep their places
        let in_place = !self.built_for.is_empty();
        let tasks = self.view != View::Tags;
        if tasks && !same_set(&self.built_for, &want) && !(in_place && self.grow()) {
            self.rebuild();
        }
        self.hold_focus();
        // space fits the view to the cards, when no text field has the keyboard
        if !ui.ctx().egui_wants_keyboard_input() && ui.input(|i| i.key_pressed(egui::Key::Space)) {
            self.fit_once = 1;
            self.fit_all = false;
        }
        // `r` resets the view: the replay stops, the layout is made again and the view is fitted
        if !ui.ctx().egui_wants_keyboard_input()
            && ui.input(|i| i.key_pressed(egui::Key::R) && !i.modifiers.any())
        {
            self.replay = None;
            self.reset_layout(true);
        }
        // every rebuild of this frame is done: the layout of the graph is set before it is shown
        if self.relayout {
            // the work reads left to right: a blocking task stands left of the one it blocks
            let s = &self.settings;
            let laid = !self.auto || self.view != View::Tasks || self.replay.is_some();
            self.unlaid = !laid;
            let state = LayoutStateLayered {
                // it runs once, for cards with no kept place; the areas view moves the cards
                // itself, a replay places each new card, and the tags are placed by `build_tags`
                triggered: laid,
                // the step between levels, and the step inside a level
                row_dist: s.card_w + s.level_gap,
                col_dist: s.card_h + s.row_gap,
                orientation: LayoutHierarchicalOrientation::LeftRight,
            };
            set_layout_state(ui, state, None);
            self.relayout = false;
        }
        self.focus_played(ui.input(|i| i.time));
        self.step_replay(ui.ctx());
        self.step_areas(ui.ctx());
        self.raise(ui.input(|i| i.time));
        if self.view == View::Tags {
            self.build_tags();
            egui::CentralPanel::default().show(ui, |ui| {
                self.open_new_task(ui, ui.max_rect());
                self.tags_canvas(ui);
            });
            self.publish_picks();
            return;
        }
        self.paint();
        card::set_copied(self.copied_task(ui.ctx()));
        egui::CentralPanel::default().show(ui, |ui| {
            // the zoom and the pan of the tab, as the owner left them
            let corner = ui.max_rect().left_top();
            self.hold_picture(ui, corner);
            let restore = std::mem::take(&mut self.restore_frame);
            if restore {
                self.put_frame(ui, corner);
            }
            self.take_view(ui, ui.max_rect());
            self.wheel_zoom(ui);
            match self.view {
                View::Areas => self.draw_areas(ui, ui.max_rect()),
                View::Tasks => self.draw_project_areas(ui, ui.max_rect()),
                // it has a canvas of its own (`tags_canvas`)
                View::Tags => {}
            }
            self.open_new_task(ui, ui.max_rect());
            self.grab_card(ui, ui.max_rect());
            // the ground is under the cards of the layer, and drawn with the view they get
            let under = ui.painter_at(ui.max_rect()).add(egui::Shape::Noop);
            let out = show_graph(
                ui,
                match self.lifts.last_mut() {
                    Some(l) => &mut l.graph,
                    None => &mut self.graph,
                },
            );
            let drawn = MetadataFrame::new(None).load(ui);
            if !self.lifts.is_empty() {
                let ground = self.ground_shapes(ui, out.response.rect, &drawn);
                let painter = ui.painter_at(out.response.rect);
                painter.set(under, egui::Shape::Vec(ground));
            }
            // the first layout of the ground is made: a focus may have its layer
            if std::mem::take(&mut self.unlaid) {
                ui.ctx().request_repaint();
            }
            if restore {
                // the library fits the view by itself in its very first frame: put it back again
                self.put_frame(ui, corner);
                ui.ctx().request_repaint();
            }
            // a drag that has no card in the hand pans the view
            if self.grab.is_none() && out.response.drag_delta() != egui::Vec2::ZERO {
                self.flight = None;
                self.held = true;
                self.way.stay();
            }
            // the flight has the view while it runs: the `fit` box waits for its end
            if self.fit && self.flight.is_none() {
                self.fit_moved(ui, out.response.rect);
            }
            if self.fit_once > 0 {
                self.fit_once -= 1;
                // the frames of the fit come one after another, with no input to wake the page
                ui.ctx().request_repaint();
                let only = if self.fit_all { None } else { self.fit_ids() };
                self.fit_view(ui, out.response.rect, only.as_ref());
            }
            self.follow(ui.input(|i| i.time));
            self.step_flight(ui, out.response.rect);
            self.keep_layout(ui, corner);
            self.bar_toggles(ui.ctx(), out.response.rect);
            self.layers_ui(ui.ctx(), out.response.rect);
            self.notice_ui(ui.ctx(), out.response.rect);
            self.route();
            self.draw_wires(ui, out.response.rect, &drawn);
            if self.motion.is_some() {
                if self.lifts.is_empty() {
                    // the levels are closed: the cards that go down are above the ground and its wires
                    let area = out.response.rect;
                    let air = self.air(ui.input(|i| i.time));
                    let seen = air.into_iter().map(|(id, s)| (id, s.seen));
                    card::set_seen(seen.collect());
                    let landing = self.air_shapes(ui, area, &drawn);
                    ui.painter_at(area).extend(landing);
                }
                ui.ctx().request_repaint();
            }
            // the card under the pointer: lit like a hovered link and previewed in the right bar
            let front = self.front();
            let card = front.hovered_node().and_then(|i| front.node(i));
            let card = card.map(|n| n.payload().0);
            if card != self.card_hover {
                self.card_hover = card;
                // the next frame shows it, also when the pointer stands still
                ui.ctx().request_repaint();
            }
            // a click beside an open menu only closes it
            let menu = self.menu.is_some();
            // on macOS a click with ctrl is a right click, which some browsers send as the main button; elsewhere
            // it adds to the picks
            let mac = ui.ctx().os() == egui::os::OperatingSystem::Mac;
            let ctrl = mac && ui.input(|i| i.modifiers.ctrl);
            let right = out.response.secondary_clicked() || ctrl && out.response.clicked();
            self.menu_ui(ui, &out.response, right.then_some(card.filter(|_| !window)));
            let bridge = !menu && !right && !window && self.bridge_ui(ui, &out.response, &drawn);
            let mut clicked = menu || right || bridge;
            let add = ui.input(|i| i.modifiers.command || i.modifiers.shift);
            let copies = self.spot_ui(ui, &out.response, &drawn);
            for c in out.changes.iter().filter(|_| !(menu || right)) {
                if let GraphChange::NodeClicked { node } = c {
                    clicked = true;
                    if let Some(id) = copies {
                        ui.ctx().copy_text(id.to_string());
                        let now = ui.input(|i| i.time);
                        *self.copied.borrow_mut() = Some((id.to_string(), now));
                        ui.ctx().request_repaint();
                    } else if let Some(id) = self.front().node(*node).map(|n| n.payload().0) {
                        self.click(id, add);
                    }
                }
            }
            if !clicked && out.response.clicked() && card.is_none() {
                self.unpick();
                let corner = out.response.rect.left_top().to_vec2();
                let at = out.response.interact_pointer_pos();
                let at = at.map(|p| drawn.screen_to_canvas_pos(p - corner));
                // inside the open layer it takes only the picks and the focus, beside it the layers too
                match self.lifts.last().zip(at) {
                    Some((l, at)) if around(&l.at).contains(at) => self.unmarked = true,
                    _ => self.go_base(ui.input(|i| i.time)),
                }
                ui.ctx().request_repaint();
            }
            // a click of the middle button on a card focuses its task, also the focused one: the
            // view flies to it again
            if out.response.clicked_by(egui::PointerButton::Middle) {
                if let Some(id) = card {
                    self.focus_on(id, ui.input(|i| i.time));
                }
            }
            self.publish_picks();
        });
    }
}

/// Where the area with the cards in `bounds` (canvas coordinates) is on the page; the canvas is at `area`.
fn area_on_page(ui: &egui::Ui, area: egui::Rect, bounds: egui::Rect) -> egui::Rect {
    let meta = MetadataFrame::new(None).load(ui);
    let bounds = bounds.expand(areas::AREA_PAD);
    let at = |p| meta.canvas_to_screen_pos(p) + area.left_top().to_vec2();
    egui::Rect::from_min_max(at(bounds.min), at(bounds.max))
}

/// Calls `draw` with what a card needs to be drawn as the view `meta` of the graph has it, by the page
/// and not by the graph view.
fn on_canvas(
    ui: &egui::Ui,
    area: egui::Rect,
    meta: &MetadataFrame,
    draw: impl FnOnce(&DrawContext),
) {
    let mut on_page = meta.clone();
    on_page.pan += area.left_top().to_vec2();
    draw(&DrawContext {
        ctx: ui.ctx(),
        painter: &ui.painter_at(area),
        style: &SettingsStyle::new(),
        is_directed: true,
        meta: &on_page,
    });
}

/// The shade over all that is under a layer, `part` of it, 0 to 1.
fn shade_of(area: egui::Rect, part: f32) -> egui::Shape {
    let shade = colors().panel.gamma_multiply(GROUND_SHADE * part);
    egui::Shape::rect_filled(area, 0.0, shade)
}

fn card_round(ctx: &DrawContext) -> egui::CornerRadius {
    let z = ctx.meta.canvas_to_screen_size(1.0);
    egui::CornerRadius::same((6.0 * z).clamp(1.0, 30.0) as u8)
}

/// The soft shadow of a card or a node of `size` at `at`, `fall` under it; none out of the page.
fn cast(
    ctx: &DrawContext,
    at: egui::Pos2,
    size: egui::Vec2,
    fall: f32,
    dark: f32,
    blur: f32,
) -> Option<egui::Shape> {
    let z = ctx.meta.canvas_to_screen_size(1.0);
    let at = ctx.meta.canvas_to_screen_pos(at) + egui::vec2(0.0, fall * z);
    let rect = egui::Rect::from_center_size(at, size * z);
    if !ctx.painter.clip_rect().intersects(rect.expand(blur * z)) {
        return None;
    }
    let color = colors().shadow.gamma_multiply(dark);
    let shape = egui::epaint::RectShape::filled(rect, card_round(ctx), color);
    Some(shape.with_blur_width(blur * z).into())
}

/// What is under a card at `place`: a faded one lets it through, and not the ground.
fn under(ctx: &DrawContext, place: egui::Rect, part: f32) -> egui::Shape {
    egui::Shape::rect_filled(place, card_round(ctx), colors().panel.gamma_multiply(part))
}

/// The bounds of the layer whose cards stand at `at`: a sheet with a border, `part` of it seen.
fn frame_of(ctx: &DrawContext, at: &HashMap<u64, egui::Pos2>, part: f32) -> Vec<egui::Shape> {
    let z = ctx.meta.canvas_to_screen_size(1.0);
    let sheet = around(at);
    let on_page = |p| ctx.meta.canvas_to_screen_pos(p);
    let sheet = egui::Rect::from_min_max(on_page(sheet.min), on_page(sheet.max));
    let round = egui::CornerRadius::same((16.0 * z).clamp(2.0, 40.0) as u8);
    let fill = colors().panel.gamma_multiply(0.55 * part);
    let stroke = egui::Stroke::new(1.5, colors().wire.gamma_multiply(0.6 * part));
    let inside = egui::StrokeKind::Inside;
    vec![
        egui::Shape::rect_filled(sheet, round, fill),
        egui::epaint::RectShape::stroke(sheet, round, stroke, inside).into(),
    ]
}

/// The cards of `graph` where they are on the canvas.
fn placed(graph: &TaskGraph) -> HashMap<u64, egui::Rect> {
    placed_as(graph, card::size().into())
}

/// The same, when they are drawn as large as `size`.
fn placed_as(graph: &TaskGraph, size: egui::Vec2) -> HashMap<u64, egui::Rect> {
    let card = |at| egui::Rect::from_center_size(at, size);
    let nodes = graph.nodes_iter();
    nodes
        .map(|(_, n)| (n.payload().0, card(n.location())))
        .collect()
}

/// The cards for the routing of the wires, by id.
fn route_cards(cards: &HashMap<u64, egui::Rect>) -> Vec<route::Card> {
    let card = |(id, card): (&u64, &egui::Rect)| route::Card {
        id: *id,
        x0: card.min.x,
        y0: card.min.y,
        x1: card.max.x,
        y1: card.max.y,
    };
    let mut out: Vec<route::Card> = cards.iter().map(card).collect();
    out.sort_by_key(|c| c.id);
    out
}

/// Shows the cards of `graph` with the zoom and the pan of the page. The fit is the page's own
/// (`fit_view`), never the one of the library. The library fits a view it draws for the first time,
/// and it knows a view by the id of its place in the page, which changes when a bar opens or closes:
/// the id is given here, so the view is the same one whatever is around it.
fn show_graph(ui: &mut egui::Ui, graph: &mut TaskGraph) -> GraphViewResponse {
    let own = egui::UiBuilder::new().scope_id(egui::Id::unique("tf graph"));
    ui.scope_builder(own, |ui| {
        GraphView::<LayoutStateLayered, LayoutLayered>::new()
            .with_navigations(
                &SettingsNavigation::new()
                    .with_fit_to_screen_enabled(false)
                    .with_zoom_and_pan_enabled(true),
            )
            .with_interactions(
                &SettingsInteraction::new()
                    .with_dragging_enabled(false)
                    .with_node_clicking_enabled(true),
            )
            .with_styles(&SettingsStyle::new().with_labels_always(true))
            .show(ui, graph)
    })
    .inner
}

const CODE_HINT: &str =
    "the questions of the agent to the codegraph index of the project (`tf code`): how many, how long they \
     took, with the update of the index and a wait for your permission, and how much the agent read. The \
     ones of its subagents are not counted. The log has each of them";

/// What the cost of a session is.
const SKILLS_HINT: &str =
    "Claude Code marks each answer with the skill that was loaded last: a row is what was done under \
     that mark, and not what the skill itself costs. `no skill` is the rest";

const COST_HINT: &str =
    "what the session added so far: its tokens at the public prices of the Claude \
                         API. On a subscription it is an equivalent, not a bill. A `?` stands for \
                         answers of a model whose price tf does not know";

/// How much of the ground the shade over it hides.
const GROUND_SHADE: f32 = 0.72;

/// The version of tf under the logo, and its update, in the row it is given. Only a click asks the
/// repository for its version.
fn version_ui(ui: &mut egui::Ui, v: &model::Version) {
    use model::Update;
    if v.now.is_empty() {
        return;
    }
    let click = |what| UPDATE.with(|u| u.set(Some(what)));
    let small =
        |text: &str, color| egui::Label::new(RichText::new(text).small().color(color)).wrap();
    let link = |ui: &mut egui::Ui, text: &str, hint: &str, what| {
        let link = ui.link(RichText::new(text).small());
        if link.on_hover_text(hint).clicked() {
            click(what);
        }
    };
    let muted = colors().muted;
    let (color, hint) = match v.stable {
        true => (colors().green, "stable: a semver tag"),
        false => (muted, "dev: no semver tag of its own"),
    };
    ui.add(small(&v.now, color)).on_hover_text(hint);
    if let Some(at) = v.at {
        let since = ago(now_secs().saturating_sub(at));
        let text = format!("{} · {since} ago", model::utc(at));
        let hint = "when this version was committed";
        ui.add(small(&text, muted)).on_hover_text(hint);
    }
    match v.state {
        Update::Checking => drop(ui.add(small("checking...", muted))),
        Update::Updating => drop(ui.add(small("updating...", colors().blue))),
        Update::Restarting => drop(ui.add(small("restarting...", colors().blue))),
        Update::Installed => {
            ui.add(small("installed", colors().blue));
            let hint = "the plans that agents are making now are lost";
            let danger = RichText::new(" danger ").small().color(colors().ink);
            ui.label(danger.background_color(model::Danger::Danger.color()));
            link(ui, "restart now", hint, "restart");
        }
        Update::Newer => {
            let hint = "runs `tf update` and restarts the ui; `main` has this version";
            link(ui, &format!("update to {}", v.note), hint, "update");
        }
        Update::Rest | Update::Latest | Update::Failed => {
            if v.state == Update::Latest {
                ui.add(small("the latest", colors().green));
            }
            let hint = "asks the repository of tf which version `main` has";
            link(ui, "check for updates", hint, "check");
        }
    }
}

/// The link that stops the server, and the question before it when something still works.
fn stop_ui(ui: &mut egui::Ui) {
    let link = ui.link(RichText::new("stop the server").small());
    let hint = "ends the server of tf on this machine; `tf ui` starts it again";
    if link.on_hover_text(hint).clicked() {
        STOP.with(|s| s.set(Some("stop")));
    }
    let work = WORK.with(|w| w.borrow().clone());
    if work.is_empty() {
        return;
    }
    let id = egui::Id::unique("sure of the stop");
    let asked = egui::Modal::new(id).show(ui.ctx(), |ui| {
        ui.set_max_width(420.0);
        ui.label(RichText::new("still working").strong());
        ui.label(work.replace("* ", ""));
        ui.add_space(4.0);
        let means = "the agents that implement go on, but the page does not see their end; the plans that are being \
                     made are lost; the queue goes on with the next `tf ui`";
        ui.label(RichText::new(means).color(colors().warn));
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if ui.button("stop all the same").clicked() {
                STOP.with(|s| s.set(Some("stop yes")));
                ui.close();
            }
            if ui.button("keep it running").clicked() {
                ui.close();
            }
        });
    });
    if asked.should_close() {
        set_work("");
    }
}

/// The sign of the account: its colour and what it says; None while the ui says nothing of it.
fn account_sign(a: &model::Account) -> Option<(Color32, String)> {
    let c = colors();
    match (a.doing.as_str(), a.state.as_str()) {
        ("login", _) => Some((c.blue, "claude waits for the login in the browser".into())),
        ("logout", _) => Some((c.blue, "claude logs out".into())),
        (_, "in") => Some((c.green, format!("claude is logged in as {}", a.email))),
        (_, "out") => Some((c.fail, "claude is not logged in: no agent can work".into())),
        (_, "") => None,
        _ => Some((c.muted, "claude does not say who is logged in".into())),
    }
}

/// The dot of `account_sign`, with what it says on hover.
fn account_dot(ui: &mut egui::Ui, a: &model::Account) {
    let Some((color, says)) = account_sign(a) else {
        return;
    };
    let size = egui::vec2(8.0, ui.text_style_height(&egui::TextStyle::Small));
    let (r, dot) = ui.allocate_exact_size(size, egui::Sense::hover());
    ui.painter().circle_filled(r.center(), 3.0, color);
    dot.on_hover_text(says);
}

/// Who Claude Code works for, in a row under the version, with the login and the logout. A logout while sessions run is
/// asked once more: the sessions go on, but may fail.
fn account_ui(ui: &mut egui::Ui, input: &Input) {
    let a = &input.account;
    if a.state.is_empty() {
        return;
    }
    let muted = colors().muted;
    let small =
        |text: &str, color| egui::Label::new(RichText::new(text).small().color(color)).wrap();
    let link = |ui: &mut egui::Ui, text: &str, hint: &str| {
        let link = ui.link(RichText::new(text).small());
        link.on_hover_text(hint).clicked()
    };
    let click = |what| ACCOUNT.with(|c| c.set(Some(what)));
    let runs = |s: &&model::Session| s.ended.is_none() && !s.claude.is_empty() || s.answers;
    let runs = input.all_sessions().filter(runs).count();
    ui.horizontal_wrapped(|ui| {
        account_dot(ui, a);
        match (a.doing.as_str(), a.state.as_str()) {
            ("login", _) => {
                ui.add(small("waiting for the browser...", colors().blue));
                let hint = "the page of the login did not open by itself: open it here";
                if a.url.starts_with("https://") && link(ui, "open the login page", hint) {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(&a.url));
                }
                if link(ui, "cancel", "ends the login: the account stays as it was") {
                    click("cancel");
                }
            }
            ("logout", _) => drop(ui.add(small("logging out...", colors().blue))),
            (_, "in") => {
                let plan = match a.plan.as_str() {
                    "" => String::new(),
                    plan => format!(" · {plan}"),
                };
                ui.add(small(&format!("claude: {}{plan}", a.email), muted));
                let out = ui.link(RichText::new("log out").small());
                let out = out.on_hover_text("logs claude out on this machine");
                if runs == 0 {
                    if out.clicked() {
                        click("logout");
                    }
                    return;
                }
                let run = if runs == 1 {
                    "1 session runs"
                } else {
                    &format!("{runs} sessions run")
                };
                let id = egui::Id::unique("sure of the logout");
                pop_list(&out, id, |ui| {
                    let text = format!("{run} now and may fail without a login: tf ends none");
                    ui.add(small(&text, colors().warn));
                    ui.horizontal_wrapped(|ui| {
                        if ui.small_button("log out all the same").clicked() {
                            click("logout");
                            ui.close();
                        }
                        if ui.small_button("stay logged in").clicked() {
                            ui.close();
                        }
                    });
                });
            }
            (_, state) => {
                let (text, color) = match state {
                    "out" => ("claude: not logged in", colors().fail),
                    _ => ("claude: the account is not known", muted),
                };
                ui.add(small(text, color));
                let hint = "logs in with a Claude subscription: the page of the login opens in the browser";
                if link(ui, "log in", hint) {
                    click("login");
                }
            }
        }
    });
}

/// The way to turn on the notifications of the browser, until they are on: it asks only after a click.
fn notify_ui(ui: &mut egui::Ui) {
    let small = |text| RichText::new(text).small();
    match NOTIFY.with(Cell::get) {
        Notify::Fine => {}
        Notify::Ask => {
            let link = ui.link(small("notifications: turn on"));
            let says = "the browser asks you once; then it tells you when a session waits for you and this page is \
                        not in focus";
            if link.on_hover_text(says).clicked() {
                ALLOW.with(|a| a.set(true));
            }
        }
        Notify::Blocked => {
            let text = small("notifications: blocked in the browser").color(colors().muted);
            let says = "allow them for this page in the site settings of the browser";
            ui.label(text).on_hover_text(says);
        }
    }
}

/// What the update and the account say beside their rows, in one line that is always there: a note that comes or
/// goes moves nothing. The hover has all of it.
fn notes_ui(ui: &mut egui::Ui, v: &model::Version, a: &model::Account) {
    use model::Update;
    let c = colors();
    let update = match v.state {
        Update::Installed if v.note.is_empty() => "restarts when the plans are done".to_string(),
        Update::Installed => format!(
            "restarts when the plans are done; an agent works in {}",
            v.note
        ),
        Update::Updating | Update::Failed => v.note.clone(),
        _ => String::new(),
    };
    let notes = [update, a.note.clone()];
    let notes: Vec<String> = notes.into_iter().filter(|n| !n.is_empty()).collect();
    let failed = v.state == Update::Failed || !a.note.is_empty();
    let text = match notes.is_empty() {
        true => " ".to_string(),
        false => notes.join(" · "),
    };
    let text = RichText::new(text).small();
    let text = text.color(if failed { c.fail } else { c.muted });
    // the label shows the whole text on hover when it does not fit
    ui.add(egui::Label::new(text).truncate());
}

/// The name of a section of the sessions bar, and how many sessions it shows under it.
fn section_name(ui: &mut egui::Ui, name: &str, shown: usize) {
    ui.horizontal(|ui| {
        ui.label(theme::heavy(ui, name));
        let count = RichText::new(shown.to_string()).small();
        ui.label(count.color(colors().muted));
    });
}

/// How many sessions plan, are planned and implement now, in every project, whatever the filters say:
/// in one row, the sign of the phase and the number, faded when it is none. The
/// hover says what each counts.
fn counters_ui(ui: &mut egui::Ui, input: &Input) -> egui::Response {
    // from a dot to its number, and from a number to the next dot
    const DOT: f32 = 11.0;
    const GAP: f32 = 10.0;
    let counts = model::Phase::ALL.map(|p| (p, p.count(input)));
    let font = egui::FontId::proportional(10.0);
    let number = |ui: &egui::Ui, n: usize, color| {
        ui.painter()
            .layout_no_wrap(n.to_string(), font.clone(), color)
    };
    let widths = counts.map(|(_, n)| number(ui, n, colors().text).size().x);
    let width = widths.iter().map(|w| DOT + w + GAP).sum::<f32>() - GAP;
    let (rect, block) = ui.allocate_exact_size(egui::vec2(width, 14.0), egui::Sense::hover());
    let (mut x, y) = (rect.left(), rect.center().y);
    for (phase, n) in counts {
        let fade = if n == 0 { 0.4 } else { 1.0 };
        let dot = egui::pos2(x + 3.5, y);
        let color = phase.color().gamma_multiply(fade);
        progress::phase_sign(ui.painter(), phase, dot, 3.5, color);
        let color = colors().text.gamma_multiply(fade);
        let text = number(ui, n, color);
        let at = egui::pos2(x + DOT, y - text.size().y / 2.0);
        x = at.x + text.size().x + GAP;
        ui.painter().galley(at, text, color);
    }
    block.on_hover_ui(|ui| {
        for (phase, n) in counts {
            let what = match phase {
                model::Phase::Grooming => "tasks that are groomed, or whose result waits for you",
                model::Phase::Planning => "sessions that plan, or whose plan waits for you",
                model::Phase::Planned => "saved plans that wait for their start",
                model::Phase::Implementing => {
                    "sessions that implement, or do what you chose as their end"
                }
            };
            ui.horizontal(|ui| {
                let size = egui::Vec2::splat(DOT);
                let (at, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                progress::phase_sign(ui.painter(), phase, at.center(), 3.5, phase.color());
                let name = format!("{} {n}", phase.name());
                ui.label(theme::heavy(ui, name).color(phase.color()));
                ui.label(RichText::new(what).small().color(colors().muted));
            });
        }
    })
}

/// The symbol of a theme, a sun or a moon, in the colour of the quiet texts: painted, for the ones of
/// the font have colours of their own.
fn sun_or_moon(ui: &mut egui::Ui, of: egui::Theme) -> egui::Response {
    let size = egui::Vec2::splat(14.0);
    let (rect, symbol) = ui.allocate_exact_size(size, egui::Sense::click());
    let color = match symbol.hovered() {
        true => colors().text,
        false => colors().muted,
    };
    let (at, paint) = (rect.center(), ui.painter());
    match of {
        egui::Theme::Light => {
            paint.circle_filled(at, 3.0, color);
            for i in 0..8 {
                let ray = egui::Vec2::angled(i as f32 * std::f32::consts::TAU / 8.0);
                let ends = [at + ray * 4.6, at + ray * 6.6];
                paint.line_segment(ends, egui::Stroke::new(1.2, color));
            }
        }
        egui::Theme::Dark => {
            paint.circle_filled(at, 5.5, color);
            paint.circle_filled(at + egui::vec2(2.6, -1.8), 4.8, colors().panel);
        }
    }
    symbol.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The `tf` mark: two letters of a 5x7 pixel font, drawn as squares (no font, the same everywhere).
fn logo(ui: &mut egui::Ui) {
    // square, even strokes, no curls: 4 columns a letter and one empty between them
    const GLYPHS: [[&str; 7]; 2] = [
        [".#..", ".#..", "####", ".#..", ".#..", ".#..", ".###"],
        [".###", ".#..", "####", ".#..", ".#..", ".#..", ".#.."],
    ];
    const CELL: f32 = 4.0;
    const PITCH: usize = 5;
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2((GLYPHS.len() * PITCH - 1) as f32 * CELL, 7.0 * CELL),
        egui::Sense::hover(),
    );
    let painter = ui.painter_at(rect);
    for (g, glyph) in GLYPHS.iter().enumerate() {
        for (y, row) in glyph.iter().enumerate() {
            for (x, c) in row.chars().enumerate() {
                if c == '#' {
                    let at =
                        rect.min + egui::vec2(((g * PITCH + x) as f32) * CELL, y as f32 * CELL);
                    painter.rect_filled(
                        egui::Rect::from_min_size(at, egui::Vec2::splat(CELL)),
                        0.0,
                        colors().logo,
                    );
                }
            }
        }
    }
}

/// The id of the input of the open search.
const SEARCH_ID: &str = "search";

/// How many names a search offers.
pub(crate) const NAMES: usize = 5;

/// The width of a search whose bar is hidden.
const OVERLAY_WIDTH: f32 = 360.0;

/// A text box: flat, tall, full width, with its hint inside.
pub(crate) fn flat_input(
    ui: &mut egui::Ui,
    text: &mut String,
    hint: &str,
    id: egui::Id,
) -> egui::Response {
    ui.scope(|ui| {
        let v = ui.visuals_mut();
        v.extreme_bg_color = colors().input;
        v.widgets.inactive.bg_stroke = egui::Stroke::NONE;
        v.widgets.hovered.bg_stroke = egui::Stroke::NONE;
        v.widgets.inactive.corner_radius = 3.0.into();
        v.widgets.hovered.corner_radius = 3.0.into();
        v.selection.stroke = egui::Stroke::new(1.0, colors().blue);
        ui.add(
            egui::TextEdit::singleline(text)
                .id(id)
                .hint_text(hint)
                .margin(egui::vec2(8.0, 7.0))
                .desired_width(f32::INFINITY),
        )
    })
    .inner
}

/// The name of the field of a title, and at the right how many characters the title has and may have: orange when it
/// is longer. The row is always there.
pub(crate) fn title_count(ui: &mut egui::Ui, name: &str, title: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(name).small().color(colors().muted));
        let right = egui::Layout::right_to_left(egui::Align::Center);
        ui.with_layout(right, |ui| {
            let n = title.trim().chars().count();
            let color = match n > model::TITLE {
                true => colors().orange,
                false => colors().muted,
            };
            let text = RichText::new(format!("{n}/{}", model::TITLE)).small();
            let hint = "it is the title of the commit too: the grooming shortens a longer one";
            ui.label(text.color(color)).on_hover_text(hint);
        });
    });
}

/// A flat text box whose text is kept under `id` while the owner types; it starts with `first`.
/// Returns the text and the box.
fn kept_input(
    ui: &mut egui::Ui,
    id: egui::Id,
    hint: &str,
    first: &str,
) -> (String, egui::Response) {
    let mut text: String = ui
        .data(|d| d.get_temp(id))
        .unwrap_or_else(|| first.to_string());
    let r = flat_input(ui, &mut text, hint, id.with("box"));
    ui.data_mut(|d| d.insert_temp(id, text.clone()));
    (text, r)
}

/// `kept_input` with several lines.
fn kept_text(ui: &mut egui::Ui, id: egui::Id, hint: &str, first: &str) -> (String, egui::Response) {
    let mut text: String = ui
        .data(|d| d.get_temp(id))
        .unwrap_or_else(|| first.to_string());
    let r = flat_text(ui, &mut text, hint, id.with("box"), 3);
    ui.data_mut(|d| d.insert_temp(id, text.clone()));
    (text, r)
}

/// `flat_input` with several lines, `rows` of them when it is empty.
pub(crate) fn flat_text(
    ui: &mut egui::Ui,
    text: &mut String,
    hint: &str,
    id: egui::Id,
    rows: usize,
) -> egui::Response {
    ui.scope(|ui| {
        let v = ui.visuals_mut();
        v.extreme_bg_color = colors().input;
        v.widgets.inactive.bg_stroke = egui::Stroke::NONE;
        v.widgets.hovered.bg_stroke = egui::Stroke::NONE;
        v.selection.stroke = egui::Stroke::new(1.0, colors().blue);
        ui.add(
            egui::TextEdit::multiline(text)
                .id(id)
                .hint_text(hint)
                .margin(egui::vec2(8.0, 7.0))
                .desired_rows(rows)
                .desired_width(f32::INFINITY),
        )
    })
    .inner
}

/// What the owner types for a task in its details: its title and description, or, for an open one, what a model
/// should change (`regroom`). The server writes it, or says why not.
struct Form {
    regroom: bool,
    title: String,
    /// The description, or the words for the model.
    text: String,
    /// The title and the description the owner started from: the server writes over no others.
    was: (String, String),
    /// The id of the model that grooms; empty for the one of the hook.
    model: String,
    sent: bool,
    why: String,
}

impl Form {
    fn new(regroom: bool, title: &str, body: &str) -> Form {
        Form {
            regroom,
            title: title.into(),
            text: if regroom { String::new() } else { body.into() },
            was: (title.into(), body.into()),
            model: String::new(),
            sent: false,
            why: String::new(),
        }
    }

    /// Draws the form of the task `id` and sends it when the owner says so. True when they cancel it.
    fn ui(&mut self, ui: &mut egui::Ui, id: u64, models: &[model::Model]) -> bool {
        let of = |name: &str| egui::Id::unique(("form", id, name));
        let mut cancel = false;
        ui.add_space(4.0);
        ui.add_enabled_ui(!self.sent, |ui| {
            let (ready, name) = if self.regroom {
                let hint = "what to change or improve";
                flat_text(ui, &mut self.text, hint, of("text"), 3);
                groom_model_row(ui, models, &mut self.model);
                (!self.text.trim().is_empty(), "groom again")
            } else {
                title_count(ui, "title", &self.title);
                flat_input(ui, &mut self.title, "title", of("title"));
                let hint = "what is wanted and why, in markdown";
                flat_text(ui, &mut self.text, hint, of("text"), 6);
                let same = (&self.title, &self.text) == (&self.was.0, &self.was.1);
                (!same && !self.title.trim().is_empty(), "save")
            };
            ui.horizontal(|ui| {
                let text = RichText::new(name).color(colors().ink).strong();
                let b = egui::Button::new(text).fill(colors().green);
                if ui.add_enabled(ready, b).clicked() {
                    self.send(id);
                }
                cancel = ui.button("cancel").clicked();
            });
        });
        if !self.why.is_empty() {
            let why = RichText::new(&self.why).small().color(colors().warn);
            ui.add(egui::Label::new(why).wrap());
        }
        ui.add_space(4.0);
        cancel
    }

    fn send(&mut self, id: u64) {
        (self.sent, self.why) = (true, String::new());
        if self.regroom {
            let path = format!("grooming/{id}/regroom?model={}", self.model);
            return App::groom_say(path, self.text.trim().into());
        }
        let body = serde_json::json!({"title": self.title.trim(), "desc": self.text,
            "was_title": self.was.0, "was_desc": self.was.1});
        App::groom_say(format!("task/{id}/edit"), body.to_string());
    }
}

/// Draws the content of a bar in the room it has, and takes just that room. A panel of egui is as
/// wide as its content and keeps that width for the next frame: content that fills the bar and is a
/// little too wide would widen it in every frame. Here it is cut at the edge of the bar.
fn in_the_room(ui: &mut egui::Ui, content: impl FnOnce(&mut egui::Ui)) {
    let room = ui.available_rect_before_wrap();
    content(&mut ui.new_child(egui::UiBuilder::new().max_rect(room)));
    ui.advance_cursor_after_rect(room);
}

/// What `apply` does with the `found` tasks.
fn found_text(found: usize) -> String {
    match found {
        0 => "nothing matches".into(),
        1 => "apply · 1 task".into(),
        n => format!("apply · {n} tasks"),
    }
}

/// The two names of the switch of a search.
const MODES: [&str; 2] = ["or", "and"];

fn mode_text(name: &str) -> RichText {
    RichText::new(name).size(12.0)
}

/// The width of the switch of a search: the wider name fits, so that a click moves nothing.
fn mode_width(ui: &egui::Ui) -> f32 {
    let wide = |name| {
        let text = egui::WidgetText::from(mode_text(name));
        let wrap = Some(egui::TextWrapMode::Extend);
        let galley = text.into_galley(ui, wrap, f32::INFINITY, egui::TextStyle::Button);
        galley.size().x
    };
    let text = MODES.into_iter().map(wide).fold(0.0, f32::max);
    (text + 2.0 * ui.spacing().button_padding.x).ceil()
}

/// `text` on the hover of `r`; no text is no hover.
pub(crate) fn hover(r: egui::Response, text: &str) -> egui::Response {
    if text.is_empty() {
        return r;
    }
    r.on_hover_text(text)
}

/// The input of the search `o`: the chip of the mode (none in the full text), the text, and the switch at
/// the right: `or` finds what matches any of the values, `and` what matches all of them.
fn input_ui(ui: &mut egui::Ui, pick: &mut Pick, o: Overlay, id: egui::Id) -> egui::Response {
    let hint = match (o.by, o.of) {
        (By::Text, Of::Tasks) => "search tasks   :p project   :t tag",
        (By::Text, Of::Sessions) => "search sessions   :p project   :t tag",
        (By::Projects, _) => "search project",
        (By::Tags, _) => "search tag",
    };
    let frame = egui::Frame::new()
        .fill(colors().input)
        .corner_radius(3.0)
        .inner_margin(egui::Margin::symmetric(6, 4));
    let row = frame.show(ui, |ui| {
        ui.horizontal(|ui| {
            if o.by != By::Text {
                let says = "backspace in the empty input goes back to the full text";
                ui.add(chip(o.by.name(), colors().blue).sense(egui::Sense::hover()))
                    .on_hover_text(says);
            }
            let mode_w = mode_width(ui);
            let width = ui.available_width() - mode_w - ui.spacing().item_spacing.x;
            let text = egui::TextEdit::singleline(&mut pick.query)
                .id(id)
                .hint_text(hint)
                .frame(egui::Frame::NONE)
                .vertical_align(egui::Align::Center)
                .desired_width(width);
            let r = ui.add_sized([width, ui.spacing().interact_size.y], text);
            let says = match pick.all {
                true => "every value must match; a click makes it any of them",
                false => "any value is enough; a click asks for all of them",
            };
            let mode = egui::Button::new(mode_text(MODES[usize::from(pick.all)]));
            let mode = ui.add_sized([mode_w, r.rect.height()], mode.selected(pick.all));
            if mode.on_hover_text(says).clicked() {
                pick.all = !pick.all;
            }
            r
        })
        .inner
    });
    row.inner
}

/// The values chosen in one mode of a search, as chips. Between them stands
/// how they go together. Nothing is drawn when there is none. Returns the one that was clicked, to take it out.
fn chips_ui(
    ui: &mut egui::Ui,
    values: &BTreeSet<String>,
    all: bool,
    by: By,
    tags: &[model::Tag],
) -> Option<String> {
    if values.is_empty() {
        return None;
    }
    let mut remove = None;
    ui.horizontal_wrapped(|ui| {
        for (i, name) in values.iter().enumerate() {
            if i > 0 {
                let word = MODES[usize::from(all)];
                ui.label(RichText::new(word).small().weak());
            }
            let r = ui.add(chip(&format!("{name} ×"), by.color(name)));
            if hover(r, &by.mean(tags, name)).clicked() {
                remove = Some(name.clone());
            }
        }
    });
    remove
}

/// `chips_ui` of a box of a search.
fn pick_ui(ui: &mut egui::Ui, pick: &mut Pick, by: By, tags: &[model::Tag]) {
    if let Some(name) = chips_ui(ui, &pick.sel, pick.all, by, tags) {
        pick.sel.remove(&name);
    }
}

/// What a bar shows of its search: a link that opens it, with its key. Returns whether it was clicked.
fn search_ui(ui: &mut egui::Ui, key: &str) -> bool {
    let open = ui.horizontal(|ui| {
        let link = ui.link("search");
        ui.label(RichText::new(key).small().weak());
        link.on_hover_text("by text, `:p` by project, `:t` by tag")
            .clicked()
    });
    open.inner
}

/// The names of a group that fit the typed text and are not chosen yet, as a task is found
/// (`tf_search::task`): a fuzzy match of the name, the closest first, then one of a sentence
/// in what the tag means; then the one with more tasks, then by name.
pub(crate) fn fit<'a>(
    count: &BTreeMap<&'a str, usize>,
    tags: &[model::Tag],
    chosen: &BTreeSet<String>,
    query: &str,
) -> Vec<(&'a str, usize)> {
    let mut fit: Vec<(tf_search::Match, &str, usize)> = count
        .iter()
        .filter(|(g, _)| !chosen.contains(**g))
        .filter_map(|(g, n)| {
            let score = tf_search::task(query, "", g, &model::described(tags, g))?;
            Some((score, *g, *n))
        })
        .collect();
    fit.sort_by(|a, b| a.0.cmp(&b.0).then(b.2.cmp(&a.2)).then(a.1.cmp(b.1)));
    fit.into_iter().map(|(_, g, n)| (g, n)).collect()
}

/// How many times each name comes.
fn count<'a>(names: impl Iterator<Item = &'a String>) -> BTreeMap<&'a str, usize> {
    let mut out = BTreeMap::new();
    for name in names {
        *out.entry(name.as_str()).or_default() += 1;
    }
    out
}

/// The number of sessions that have each tag (`model::session_tags`).
fn session_tag_counts(input: &Input) -> BTreeMap<&str, usize> {
    let mut out = BTreeMap::new();
    for tag in input
        .all_sessions()
        .flat_map(|s| model::session_tags(input, s))
    {
        *out.entry(tag).or_default() += 1;
    }
    out
}

/// The number of sessions, running, planned and ended, of each project (`Session::root`), for the search
/// of the left bar.
fn session_counts(input: &Input) -> BTreeMap<&str, usize> {
    let mut out = BTreeMap::new();
    for s in input.all_sessions() {
        if !s.root.is_empty() {
            *out.entry(s.root.as_str()).or_default() += 1;
        }
    }
    out
}

/// A row of the chips of the statuses, of the types or of the priorities, after its name.
fn chip_row<const N: usize>(ui: &mut egui::Ui, name: &str, chips: [(&mut bool, &str, Color32); N]) {
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(name).small().weak());
        let hint = "show the tasks of any value that is on in this row; a row with none on lets \
                    every task through, and a task passes every row. `apply` makes a level of them; a \
                    click on a chip of a level takes that level back";
        for (on, text, color) in chips {
            filter_chip(ui, on, text, color, hint);
        }
    });
}

/// What the default model of a grooming is, for a hint.
const GROOM_DEFAULT: &str =
    "the model the hook `groom` names: Haiku, unless a `groom.md` of yours says another";

/// `$4 in, $20 out for a million tokens`, under what the model is good for.
fn model_hint(m: &model::Model) -> String {
    format!("{}\n{} for a million tokens", m.good, m.price)
}

/// The models as a list where a click starts with one: a button for each. With `default` the first one is
/// the model of the hook that grooms. `advice` marks a model as recommended and says why. Returns the id of
/// the clicked one, empty for the default.
fn model_list_ui(
    ui: &mut egui::Ui,
    models: &[model::Model],
    default: bool,
    advice: Option<&model::Advice>,
) -> Option<String> {
    let mut picked = None;
    if default && App::offer(ui, "default", GROOM_DEFAULT, false) {
        picked = Some(String::new());
    }
    for m in models {
        let first = advice.is_some_and(|a| a.model == m.id);
        if App::offer(ui, &m.name, &model_hint(m), first) {
            picked = Some(m.id.clone());
        }
    }
    // under the whole list: it comes while the list is open, and no button may move then
    if let Some(a) = advice {
        let why = RichText::new(format!("{} · {}", a.size, a.why)).small();
        ui.add(egui::Label::new(why.color(colors().muted)).wrap());
    }
    picked
}

/// A button of a row of ways on: the `first` one, which the owner most likely wants, is filled with `color`.
fn way_on(name: &str, first: bool, color: Color32) -> egui::Button<'static> {
    match first {
        true => egui::Button::new(RichText::new(name).color(colors().ink).strong()).fill(color),
        false => egui::Button::new(name.to_string()),
    }
}

/// The button that opens a hidden bar: a chevron that points to the right (`way` 1) or to the left (-1), half
/// seen until the pointer is on it.
fn chevron(ui: &mut egui::Ui, way: f32, hint: &str) -> egui::Response {
    let (rect, r) = ui.allocate_exact_size(egui::Vec2::splat(40.0), egui::Sense::click());
    let part = if r.hovered() { 1.0 } else { 0.4 };
    let painter = ui.painter();
    let round = rect.width() / 2.0;
    painter.circle_filled(rect.center(), round, colors().paper.gamma_multiply(part));
    let line = |color: Color32, w| egui::Stroke::new(w, color.gamma_multiply(part));
    painter.circle_stroke(rect.center(), round - 0.5, line(colors().muted, 1.0));
    let at = |x: f32, y: f32| rect.center() + egui::vec2(x * way, y);
    let tip = vec![at(-4.0, -9.0), at(5.0, 0.0), at(-4.0, 9.0)];
    painter.add(egui::Shape::line(tip, line(colors().text, 3.0)));
    if r.clicked() {
        ui.ctx().request_repaint();
    }
    r.on_hover_text(hint)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// What a click on `button` opens and closes: a list over the page, at the button, so that nothing under it
/// moves. A click beside it closes it, and one list is open at a time. None while it is closed.
fn pop_list<R>(
    button: &egui::Response,
    id: egui::Id,
    content: impl FnOnce(&mut egui::Ui) -> R,
) -> Option<R> {
    const WIDTH: f32 = 300.0;
    let popup = egui::Popup::from_toggle_button_response(button)
        .id(id)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .align(egui::RectAlign::BOTTOM_START)
        .width(WIDTH);
    let shown = popup.show(|ui| {
        ui.set_width(WIDTH);
        content(ui)
    });
    shown.map(|s| s.inner)
}

/// The models for a grooming that another button starts: a click selects one. `picked` is its id, empty for
/// the default.
pub fn groom_model_row(ui: &mut egui::Ui, models: &[model::Model], picked: &mut String) {
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("model").small().color(colors().muted));
        let b = theme::choice(ui, picked.is_empty(), "default");
        if b.on_hover_text(GROOM_DEFAULT).clicked() {
            picked.clear();
        }
        for m in models {
            let b = theme::choice(ui, *picked == m.id, &m.name);
            if b.on_hover_text(model_hint(m)).clicked() {
                *picked = m.id.clone();
            }
        }
    });
}

/// The row of the time filter: the start and the end of the interval as two sliders that share the
/// width, each over the whole `axis`, under them the interval as text, and the chips of the usual ones,
/// counted from the time `now`: the interval is the one of all the chips that are on, and a slider that is
/// moved switches them off.
fn time_row(
    ui: &mut egui::Ui,
    span: &mut model::Span,
    presets: &mut model::Presets,
    axis: (u64, u64),
    now: u64,
) {
    fn slider(at: &mut u64, axis: (u64, u64)) -> egui::Slider<'_> {
        egui::Slider::new(at, axis.0..=axis.1)
            .show_value(false)
            .smart_aim(false)
    }
    // the days go on while the page is open
    if presets.any() {
        *span = presets.span(now);
    }
    ui.horizontal(|ui| {
        // the hint is on the name: on a slider it would cover the interval while it is dragged
        ui.label(RichText::new("time").small().weak())
            .on_hover_text(
            "show the tasks made from the time of the left slider to the one of the right, both \
                 included; a slider at its border sets no limit",
        );
        let gap = ui.spacing().item_spacing.x;
        ui.spacing_mut().slider_width = ((ui.available_width() - gap) / 2.0).max(20.0);
        let (mut from, _) = span.ends(axis);
        if ui.add(slider(&mut from, axis)).changed() {
            span.set_from(axis, from);
            *presets = model::Presets::default();
        }
        let (_, mut to) = span.ends(axis);
        if ui.add(slider(&mut to, axis)).changed() {
            span.set_to(axis, to);
            *presets = model::Presets::default();
        }
    });
    // the interval that is set, also where it is outside the axis
    let from = span.from.unwrap_or(axis.0);
    let to = span.to.unwrap_or(axis.1.max(from));
    let text = format!("{} - {}", model::utc(from), model::utc(to));
    ui.add(egui::Label::new(RichText::new(text).small().weak()).wrap());
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        for (preset, on) in model::PRESETS.iter().zip(&mut presets.0) {
            let was = *on;
            let hint = "show the tasks made in these days, counted in UTC; with several on, the tasks of any \
                        of them, and with none on there is no limit";
            filter_chip(ui, on, preset.name, colors().grey, hint);
            changed |= *on != was;
        }
    });
    if changed {
        *span = presets.span(now);
    }
}

/// A switch in the panel: filled when on, an outline when off; a click flips it. `hint` says what
/// it does.
fn filter_chip(ui: &mut egui::Ui, on: &mut bool, text: &str, color: Color32, hint: &str) {
    let quiet = theme::is_quiet();
    let b = if *on {
        let (fill, ink) = theme::chip_look(color);
        let text = match quiet {
            true => theme::heavy(ui, text),
            false => RichText::new(text),
        };
        round(text.color(ink), fill)
    } else {
        let color = if quiet { colors().muted } else { color };
        round(RichText::new(text).color(color), Color32::TRANSPARENT)
            .stroke(egui::Stroke::new(1.0, color.gamma_multiply(0.5)))
    };
    if ui.add(b).on_hover_text(hint).clicked() {
        *on = !*on;
    }
}

/// The label of an option of a question. A mark of danger in front of it (`[warning]`, `[danger]`) is a
/// badge in its colour, the rest is in `ink`; the answer that is sent has the label as the agent wrote it.
fn option_text(ui: &egui::Ui, label: &str, ink: Color32) -> egui::text::LayoutJob {
    let (danger, rest) = model::Danger::of(label);
    let format = |color: Color32| egui::TextFormat {
        font_id: egui::TextStyle::Button.resolve(ui.style()),
        color,
        ..Default::default()
    };
    let mut job = egui::text::LayoutJob::default();
    if let Some(danger) = danger {
        let badge = egui::TextFormat {
            background: danger.color(),
            ..format(colors().ink)
        };
        job.append(&format!(" {} ", danger.name()), 0.0, badge);
    }
    let gap = if danger.is_some() { 8.0 } else { 0.0 };
    job.append(rest, gap, format(ink));
    job
}

/// How a task of a session looks in its card: the mark, its colour, and whether it is struck through.
/// What `tf.md` says of a closed task is over what the agent reports. Only a dropped task is struck.
fn task_mark(state: Option<model::State>, status: model::Status) -> (&'static str, Color32, bool) {
    use model::{State, Status};
    match (state, status) {
        (Some(State::Rip), _) => ("rip", State::Rip.color(), true),
        (Some(State::Done), _) | (_, Status::Done) => ("✔ done", State::Done.color(), false),
        (_, Status::Working) => ("▶ working", colors().blue, false),
        (_, Status::Blocked) => ("■ blocked", colors().orange, false),
        (_, Status::Pending) => ("·", colors().muted, false),
    }
}

/// What stands before a link to a task and is no link, after a painted check when `check`.
struct Word {
    check: bool,
    text: RichText,
}

/// The state of a task before a link to it, which says it with no colour.
fn state_word(t: &model::Task) -> Word {
    Word {
        check: false,
        text: RichText::new(t.status().0).small().color(colors().muted),
    }
}

/// A small button in the colour of a tag, or in the neutral look of the bars.
pub(crate) fn chip(text: &str, color: Color32) -> egui::Button<'static> {
    let (fill, ink) = theme::chip_look(color);
    round(RichText::new(text).color(ink), fill)
}

/// The id of the queued session whose card is dragged.
struct Dragged(u64);

/// How a chip of the list of the layers looks.
#[derive(Clone, Copy)]
struct ChipLook {
    open: bool,
    /// It is in a row whose base is not in use.
    dim: bool,
    picked: bool,
}

/// Takes an enter with ctrl, on every system, from the keys of this frame.
fn ctrl_enter(ctx: &egui::Context) -> bool {
    ctx.input_mut(|i| {
        let was = i.events.len();
        i.events.retain(|e| {
            !matches!(e, egui::Event::Key { key: egui::Key::Enter, pressed: true, modifiers, .. }
                if modifiers.ctrl)
        });
        was != i.events.len()
    })
}

/// The form of a chip.
fn round(text: RichText, fill: Color32) -> egui::Button<'static> {
    egui::Button::new(text.size(12.0))
        .fill(fill)
        .corner_radius(10)
        .small()
}

/// The images of the task `id` as links, the name and the file of each: a click opens one in a new tab, and the
/// page shows the one under the pointer (`wants_preview`).
fn images_ui(ui: &mut egui::Ui, id: u64, images: &[(String, String)]) {
    for (name, file) in images {
        let url = format!("image/{id}/{file}");
        let link = ui.link(name);
        if link.clicked() {
            ui.ctx().open_url(egui::OpenUrl::new_tab(&url));
        }
        if let Some(at) = link.hover_pos() {
            let at = at * ui.ctx().zoom_factor();
            PREVIEW.with(|p| *p.borrow_mut() = Some((url, at.x, at.y)));
        }
    }
}

/// A chip that may be chosen and is not.
pub(crate) fn plain_chip(text: &str) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text.to_string()).size(12.0))
        .corner_radius(10)
        .small()
}

/// A chip of what `tf.md` does not have yet: a dashed outline in its colour, with no fill.
pub fn new_chip(ui: &mut egui::Ui, text: &str, color: Color32) -> egui::Response {
    let text = RichText::new(text).color(colors().text).size(12.0);
    let chip = egui::Button::new(text)
        .fill(Color32::TRANSPARENT)
        .stroke(egui::Stroke::NONE)
        .corner_radius(10)
        .small();
    let r = ui.add(chip);
    let line = card::outline(r.rect.shrink(0.6), 10.0);
    let stroke = egui::Stroke::new(1.2, color);
    ui.painter()
        .extend(egui::Shape::dashed_line(&line, stroke, 4.0, 2.5));
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    const TWO: &str = r#"{"nodes":[{"id":1,"title":"a","state":"todo"},
        {"id":2,"title":"b","state":"backlog","type":"bug"}],"edges":[[1,2]]}"#;

    /// 1 (todo) blocks 2 (bug), which blocks 3 (done); 4 (todo) is alone.
    const FOUR: &str = r#"{"nodes":[{"id":1,"title":"a","state":"todo"},
        {"id":2,"title":"b","state":"backlog","type":"bug"},{"id":3,"title":"c","state":"done"},
        {"id":4,"title":"d","state":"todo"}],"edges":[[1,2],[2,3]]}"#;

    /// Focuses the task with its cones unfolded.
    fn focus_wide(app: &mut App, id: u64, now: f64) {
        app.focus_on(id, now);
        for side in [Side::Left, Side::Right] {
            app.fold(&model::half(&app.input, id, side), true);
        }
    }

    /// The focused task, when there is one.
    fn one(app: &App) -> Option<u64> {
        assert!(app.focus().len() < 2);
        app.focus().first().copied()
    }

    /// The ids of the tasks the page draws.
    fn drawn(app: &App) -> BTreeSet<u64> {
        app.shown().nodes.iter().map(|t| t.id).collect()
    }

    /// Only the cards of `ids` are drawn: a replay has revealed them and waits.
    fn draw_only(app: &mut App, ids: &[u64]) {
        app.replay = Some(Replay {
            order: ids.to_vec(),
            shown: ids.len(),
            next_at: 1e9,
            set: app.filters.cut(),
        });
    }

    /// The ids of the tasks that stay lit, None when nothing is faded.
    fn lit(app: &App) -> Option<BTreeSet<u64>> {
        app.lit().map(|l| l.into_iter().collect())
    }

    #[test]
    fn the_page_opens_with_all_on_every_task_drawn_and_none_faded() {
        let app = app(FOUR);
        assert_eq!(app.filters.chips, model::Chips::default());
        assert_eq!(drawn(&app), BTreeSet::from([1, 2, 3, 4]));
        assert_eq!(lit(&app), None);
    }

    #[test]
    fn the_filters_fade_what_they_leave_out_and_hide_nothing() {
        let mut app = app(FOUR);
        // a chip of a state
        app.filters.chips.todo = true;
        assert_eq!(drawn(&app), BTreeSet::from([1, 2, 3, 4]));
        assert_eq!(lit(&app), Some(BTreeSet::from([1, 4])));
        // the search is a filter like the chips, and narrows them
        app.filters.text.query = "d".into();
        assert_eq!(drawn(&app), BTreeSet::from([1, 2, 3, 4]));
        assert_eq!(lit(&app), Some(BTreeSet::from([4])));
        // a search that finds nothing fades every task
        app.filters.text.query = "nothing has this".into();
        assert_eq!(lit(&app), Some(BTreeSet::new()));
        app.filters.text.query.clear();
        app.filters.chips.todo = false;
        app.filters.chips.bug = true;
        assert_eq!(lit(&app), Some(BTreeSet::from([2])));
    }

    #[test]
    fn a_selection_lights_its_whole_cones_whatever_the_filters_say() {
        let mut app = app(FOUR);
        app.filters.chips.todo = true;
        // a faded card is selected: the cones of 2 are 1, 2 and 3, the todo tasks are 1 and 4
        app.click(2, false);
        assert_eq!(lit(&app), Some(BTreeSet::from([1, 2, 3])));
        // a search cuts them no more than a chip does
        app.filters.chips.todo = false;
        app.filters.text.query = "c".into();
        assert_eq!(lit(&app), Some(BTreeSet::from([1, 2, 3])));
        // several tasks
        app.multi = BTreeSet::from([2, 4]);
        assert_eq!(lit(&app), Some(BTreeSet::from([1, 2, 3, 4])));
    }

    #[test]
    fn a_task_picked_under_the_filters_is_drawn_and_its_cones_are_lit() {
        let mut app = app(FOUR);
        app.filters.chips.todo = true;
        app.drop_picks();
        // 2 is a bug, the filter leaves it out; a link of a bar focuses it
        app.focus_on(2, 5.0);
        app.drop_picks();
        app.hold_focus();
        assert_eq!((one(&app), app.selected), (Some(2), Some(2)));
        assert_eq!(app.flight, Some(Flight::new(5.0)));
        // its cones are 1 and 3: 3 is done, and lit all the same
        assert_eq!(drawn(&app), BTreeSet::from([1, 2, 3, 4]));
        assert_eq!(lit(&app), Some(BTreeSet::from([1, 2, 3])));
        assert!(!app.filters.chips.todo, "a focus drops what was picked");
    }

    #[test]
    fn a_change_of_any_filter_drops_the_selection_and_closes_no_level() {
        let mut app = app(FOUR);
        let none = (None, BTreeSet::new(), None);
        let picked = |app: &App| (app.selected, app.picks(), app.session_focus);
        // no filter changed: the picks stay
        app.click(2, false);
        app.click(4, true);
        app.drop_picks();
        assert_eq!(app.picks(), BTreeSet::from([2, 4]));
        // the text of the search drops a multiselect
        app.filters.text.query = "a".into();
        app.drop_picks();
        assert_eq!(picked(&app), none);
        // the same search typed another way is no change
        app.click(1, false);
        app.filters.text.query = " A ".into();
        app.drop_picks();
        assert_eq!(app.selected, Some(1));
        // nor is the text kept as a value, nor the mode of one value; a second one is a change,
        // and then its mode too
        app.filters.text.take_text();
        app.filters.text.all = true;
        app.drop_picks();
        assert_eq!(app.selected, Some(1));
        app.filters.text.query = "b".into();
        app.drop_picks();
        assert_eq!(picked(&app), none);
        app.click(1, false);
        app.filters.text.all = false;
        app.drop_picks();
        assert_eq!(picked(&app), none);
        app.click(1, false);
        // a chip of a state drops a selection
        app.filters.chips.done = true;
        app.drop_picks();
        assert_eq!(picked(&app), none);
        // a tag and a project do on a level too, and the level stays
        app.focus_on(1, 5.0);
        app.filters.tags.sel.insert("ui".into());
        app.drop_picks();
        assert_eq!((picked(&app), one(&app)), (none.clone(), Some(1)));
        app.focus_on(1, 5.0);
        assert!(app.filters.cut().is_empty() && app.selected == Some(1));
        app.filters.projects.sel.insert("/ui".into());
        app.drop_picks();
        assert_eq!((picked(&app), one(&app)), (none.clone(), Some(1)));
        // what is typed in the box of the tags is no filter until a tag is chosen
        app.click(1, false);
        app.filters.tags.query = "cl".into();
        app.drop_picks();
        assert_eq!(app.selected, Some(1));
    }

    #[test]
    fn the_time_filter_fades_narrows_the_others_and_drops_the_selection() {
        let mut app = app(FOUR);
        assert_eq!(app.axis, Some((1, 4)));
        app.click(1, false);
        app.filters.span.set_from((1, 4), 2);
        app.drop_picks();
        assert_eq!(app.selected, None);
        app.filters.span.set_to((1, 4), 3);
        assert_eq!(drawn(&app), BTreeSet::from([1, 2, 3, 4]));
        assert_eq!(lit(&app), Some(BTreeSet::from([2, 3])));
        // it narrows the chips and the search
        app.filters.chips.done = true;
        assert_eq!(lit(&app), Some(BTreeSet::from([3])));
        app.filters.text.query = "b".into();
        assert_eq!(lit(&app), Some(BTreeSet::new()));
    }

    #[test]
    fn the_axis_only_widens_and_an_untouched_end_lets_a_new_task_through() {
        let mut app = app(FOUR);
        app.filters.span.set_from((1, 4), 2);
        // the closed task and the first one are gone, a new one came
        let next = r#"{"nodes":[{"id":2,"title":"b","state":"todo"},
            {"id":9,"title":"new","state":"todo"}]}"#;
        app.apply(serde_json::from_str(next).unwrap());
        assert_eq!(app.axis, Some((1, 9)));
        assert_eq!(app.filtered(), HashSet::from([2, 9]));
        // an end that was moved is a time: it stays, and leaves the newer task out
        app.filters.span.set_to((1, 9), 5);
        app.apply(serde_json::from_str(&next.replace("9", "12")).unwrap());
        assert_eq!(app.axis, Some((1, 12)));
        assert_eq!(app.filters.span.ends((1, 12)), (2, 5));
        assert_eq!(app.filtered(), HashSet::from([2]));
    }

    #[test]
    fn a_time_of_the_log_is_in_utc_and_has_the_day_only_when_it_is_another_one() {
        // 2026-10-18 11:00 UTC
        let now = 1792321200;
        assert_eq!(clock(now - 60, now), "10:59 UTC");
        assert_eq!(clock(now - 11 * 3600, now), "00:00 UTC");
        assert_eq!(clock(now - 11 * 3600 - 1, now), "10-17 23:59 UTC");
    }

    #[test]
    fn the_time_row_needs_two_tasks_and_fits_the_bar() {
        let text = |app: &mut App| drawn_text(|ui| app.filters_ui(ui));
        let alone = r#"{"nodes":[{"id":1792321201,"title":"a","state":"todo"}]}"#;
        assert!(!text(&mut app(alone)).contains("UTC"));
        assert!(text(&mut app(FOUR)).contains("1970-01-01 00:00 UTC - 1970-01-01 00:00 UTC"));
        drawn_text(|ui| {
            let room = ui.max_rect().width();
            let row = ui.scope(|ui| {
                let (mut s, mut p) = Default::default();
                time_row(ui, &mut s, &mut p, (1, 4), 9)
            });
            let has = row.response.rect.width();
            assert!(has <= room, "{has} in {room}");
        });
    }

    /// Draws `draw` in a page, clicks the text `text` in it and draws it again. Returns the
    /// texts of the last frame with their places.
    fn click_text(text: &str, mut draw: impl FnMut(&mut egui::Ui)) -> Vec<(String, egui::Rect)> {
        let ctx = egui::Context::default();
        let mut show = |events: Vec<egui::Event>| {
            let size = egui::vec2(400.0, 2000.0);
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| draw(ui));
            out.textures_delta.clear();
            let texts = out.shapes.iter().filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => {
                    Some((t.galley.text().to_string(), t.visual_bounding_rect()))
                }
                _ => None,
            });
            texts.collect::<Vec<_>>()
        };
        let drawn = show(Vec::new());
        let at = drawn.iter().find(|(t, _)| t == text);
        let pos = at
            .unwrap_or_else(|| panic!("no `{text}` in {drawn:?}"))
            .1
            .center();
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::default(),
        };
        show(vec![egui::Event::PointerMoved(pos)]);
        show(vec![button(true)]);
        show(vec![button(false)]);
        show(Vec::new())
    }

    #[test]
    fn the_page_opens_with_the_last_three_days_lit_and_the_older_tasks_faded() {
        // 2027-01-01, noon: the first of the three days is 2026-12-30
        let now = 1798761600 + 43200;
        let first = 1798761600 - 2 * 86400;
        let mut app = App::blank();
        app.open_filters(now);
        let (old, new) = (first - 1, first);
        app.apply(
            serde_json::from_str(&format!(
                r#"{{"nodes":[{{"id":{old},"title":"a","state":"todo"}},
                {{"id":{new},"title":"b","state":"todo"}}]}}"#
            ))
            .unwrap(),
        );
        assert_eq!(drawn(&app), BTreeSet::from([old, new]));
        assert_eq!(lit(&app), Some(BTreeSet::from([new])));
        // it is no change of a filter: a task picked at once stays picked
        app.selected = Some(old);
        app.drop_picks();
        assert_eq!(app.selected, Some(old));
        // the chip is on, and a click on it takes the limits off
        app.selected = None;
        let axis = (old, new);
        click_text("last 3d", |ui| app.time_ui(ui, axis, 0.0));
        assert_eq!(lit(&app), None);
        assert!(app.look.is_none() && app.filters.cut().is_empty());
        // another chip is a pick of its own, without the look
        app.open_filters(now);
        click_text("today", |ui| app.time_ui(ui, axis, 0.0));
        assert_eq!(app.filters.presets.0, [true, false, false, false, false]);
        // the look is back with no pick, and a level works on every task
        app.filters.clear();
        assert_eq!(lit(&app), Some(BTreeSet::from([new])));
        let text = Values::texts(["a"].into_iter(), false);
        let cut = Cut {
            texts: text,
            ..Default::default()
        };
        assert!(app.open_filter(cut, 0.0));
        assert_eq!(lit(&app), Some(BTreeSet::from([old])));
    }

    #[test]
    fn a_click_on_a_preset_switches_it_alone_and_a_moved_slider_switches_all_off() {
        // 2026-10-18 11:00 UTC; the last task is of the day before
        let now = 1792321200;
        let axis = (now - 40 * 86400, now - 86400);
        let of = |name: &str| model::PRESETS.iter().find(|p| p.name == name).unwrap();
        for preset in model::PRESETS {
            let (mut span, mut on) = Default::default();
            let mut click = || {
                click_text(preset.name, |ui| {
                    time_row(ui, &mut span, &mut on, axis, now)
                })
            };
            let texts = click();
            let line = texts.iter().find(|(t, _)| t.contains(" - ")).unwrap();
            assert_eq!(line.0.matches("UTC").count(), 2);
            assert_eq!(span, preset.span(now), "{}", preset.name);
            click_text(preset.name, |ui| {
                time_row(ui, &mut span, &mut on, axis, now)
            });
            assert_eq!(span, model::Span::default(), "{}", preset.name);
        }
        // one is on beside the other, and goes off alone
        let (mut span, mut on) = Default::default();
        let mut click = |name: &str| {
            click_text(name, |ui| time_row(ui, &mut span, &mut on, axis, now));
            (span, on.0.iter().filter(|on| **on).count())
        };
        assert_eq!(click("yesterday"), (of("yesterday").span(now), 1));
        let both = model::Span {
            from: of("yesterday").span(now).from,
            to: None,
        };
        assert_eq!(click("today"), (both, 2));
        assert_eq!(click("yesterday"), (of("today").span(now), 1));
        // the sliders stand at the border for today: drawing them moves no end, and the next day is today
        let mut draw = |now: u64| {
            drawn_text(|ui| time_row(ui, &mut span, &mut on, axis, now));
            span
        };
        assert_eq!(draw(now), of("today").span(now));
        assert_eq!(draw(now + 86400), of("today").span(now + 86400));
        assert!(!span.holds(axis.1), "no task of today");
        // a press on the left slider moves the start there
        let (mut span, mut on) = (of("last 7d").span(now), model::Presets::default());
        on.0[3] = true;
        let ctx = egui::Context::default();
        let mut show = |events: Vec<egui::Event>| {
            let size = egui::vec2(400.0, 200.0);
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                events,
                ..Default::default()
            };
            let mut at = egui::Pos2::ZERO;
            let mut out = ctx.run_ui(input, |ui| {
                at = ui.max_rect().left_top() + egui::vec2(60.0, 9.0);
                time_row(ui, &mut span, &mut on, axis, now);
            });
            out.textures_delta.clear();
            at
        };
        let pos = show(vec![]);
        show(vec![egui::Event::PointerMoved(pos)]);
        show(vec![egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::default(),
        }]);
        assert!(!on.any(), "{on:?}");
        assert_ne!(span.from, of("last 7d").span(now).from);
    }

    fn key_with(key: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    fn typed(text: &str) -> egui::Event {
        egui::Event::Text(text.into())
    }

    /// Presses `key` with no modifier for one frame of the page, and draws one more.
    fn hit(app: &mut App, ctx: &egui::Context, key: egui::Key) {
        frame(app, ctx, vec![key_with(key, egui::Modifiers::NONE)]);
        frame(app, ctx, vec![]);
    }

    /// Presses `/`, as a browser sends it: the key and its text.
    fn slash(app: &mut App, ctx: &egui::Context) {
        let key = key_with(egui::Key::Slash, egui::Modifiers::NONE);
        frame(app, ctx, vec![key, typed("/")]);
        frame(app, ctx, vec![]);
    }

    /// Presses ctrl+/.
    fn ctrl_slash(app: &mut App, ctx: &egui::Context) {
        let key = key_with(egui::Key::Slash, egui::Modifiers::CTRL);
        frame(app, ctx, vec![key]);
        frame(app, ctx, vec![]);
    }

    /// Clicks at `pos` with the main button.
    fn click_at(app: &mut App, ctx: &egui::Context, pos: egui::Pos2) {
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        for event in [egui::Event::PointerMoved(pos), button(true), button(false)] {
            frame(app, ctx, vec![event]);
        }
        frame(app, ctx, vec![]);
    }

    /// What is searched and how, while a search is open.
    fn open(app: &App) -> Option<(Of, By)> {
        app.overlay.map(|o| (o.of, o.by))
    }

    /// Two projects with a task each, and one with none.
    const ROOTS: &str = r#"{"roots":["dev/a","dev/b","dev/c"],"nodes":[
        {"id":1,"title":"a","state":"todo","tags":["ui"],"root":"dev/a","projects":["dev/a"]},
        {"id":2,"title":"b","state":"todo","tags":["cli"],"root":"dev/b","projects":["dev/b"]}],
        "tags":[{"name":"docs","root":"dev/a","desc":"texts for people"}]}"#;

    /// Presses ctrl+n, and draws until the window is there with the keyboard in the title.
    fn ctrl_n(app: &mut App, ctx: &egui::Context) {
        let key = key_with(egui::Key::N, egui::Modifiers::CTRL);
        frame(app, ctx, vec![key]);
        for _ in 0..3 {
            frame(app, ctx, vec![]);
        }
    }

    /// Draws a frame and says where the middle of the text `text` is.
    fn text_at(app: &mut App, ctx: &egui::Context, text: &str) -> Option<egui::Pos2> {
        texts_at(app, ctx, text).first().copied()
    }

    /// The same for every place it is at, in the order it is drawn: what lies over the page comes last.
    fn texts_at(app: &mut App, ctx: &egui::Context, text: &str) -> Vec<egui::Pos2> {
        let size = egui::vec2(1600.0, 900.0);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            eframe::App::ui(app, ui, &mut eframe::Frame::_new_kittest())
        });
        out.textures_delta.clear();
        let at = out.shapes.iter().filter_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text() == text => {
                Some(t.visual_bounding_rect().center())
            }
            _ => None,
        });
        at.collect()
    }

    fn focused(ctx: &egui::Context, name: &str) -> bool {
        ctx.memory(|m| m.has_focus(new_task::input_id(name)))
    }

    /// Gives the keyboard to an input of the window and types in it.
    fn type_in(app: &mut App, ctx: &egui::Context, name: &str, text: &str) {
        ctx.memory_mut(|m| m.request_focus(new_task::input_id(name)));
        frame(app, ctx, vec![]);
        frame(app, ctx, vec![typed(text)]);
        frame(app, ctx, vec![]);
    }

    #[test]
    fn a_task_is_typed_in_the_window_sent_and_focused() {
        let ctx = egui::Context::default();
        let mut app = app(ROOTS);
        frame(&mut app, &ctx, vec![]);
        ctrl_n(&mut app, &ctx);
        assert_eq!(app.new_task.stage, Stage::Open);
        assert!(app.input.roots.contains(&app.new_task.root));
        assert!(focused(&ctx, "description"));
        assert!(typing(), "the page does not load itself again");
        // the keys of the page are text here, and an empty title is not sent
        let left = app.left_open;
        let create = || key_with(egui::Key::Enter, egui::Modifiers::CTRL);
        frame(&mut app, &ctx, vec![create()]);
        assert_eq!(take_new(), None);
        type_in(&mut app, &ctx, "title", "[r/");
        assert_eq!((app.new_task.title.as_str(), app.left_open), ("[r/", left));
        assert_eq!(open(&app), None);
        // letters and enter in one frame: the tags get none of them
        let enter = key_with(egui::Key::Enter, egui::Modifiers::NONE);
        frame(&mut app, &ctx, vec![typed(" x"), enter]);
        frame(&mut app, &ctx, vec![]);
        assert!(focused(&ctx, "tags"));
        frame(&mut app, &ctx, vec![]);
        assert_eq!(
            (app.new_task.title.as_str(), app.new_task.tags.len()),
            ("[r/ x", 0)
        );
        type_in(&mut app, &ctx, "description", "why");
        frame(&mut app, &ctx, vec![]);
        // the title stands under the description
        let title = text_at(&mut app, &ctx, "title").unwrap();
        assert!(text_at(&mut app, &ctx, "description").unwrap().y < title.y);
        assert!(title.y < text_at(&mut app, &ctx, "images").unwrap().y);
        // a project is replaced, also by one with no task, and is never gone
        type_in(&mut app, &ctx, "project", "c");
        hit(&mut app, &ctx, egui::Key::Enter);
        assert_eq!(app.new_task.root, "dev/c");
        hit(&mut app, &ctx, egui::Key::Backspace);
        assert_eq!(app.new_task.root, "dev/c");
        type_in(&mut app, &ctx, "project", "dev/a");
        hit(&mut app, &ctx, egui::Key::Enter);
        assert_eq!(app.new_task.root, "dev/a");
        // a tag of the project, one that is new, and backspace in the empty input
        for (text, all) in [("doc", vec!["docs"]), ("cli", vec!["docs", "cli"])] {
            type_in(&mut app, &ctx, "tags", text);
            hit(&mut app, &ctx, egui::Key::Enter);
            assert_eq!(app.new_task.tags, all);
            assert!(focused(&ctx, "tags"));
        }
        hit(&mut app, &ctx, egui::Key::Backspace);
        assert_eq!(app.new_task.tags, ["docs"]);
        // a link of the kind that is on, found by words; backspace takes the last one out
        type_in(&mut app, &ctx, "links", "b");
        hit(&mut app, &ctx, egui::Key::Enter);
        assert_eq!(app.new_task.links, [(new_task::Link::After, 2)]);
        assert!(focused(&ctx, "links"));
        hit(&mut app, &ctx, egui::Key::Enter);
        assert_eq!(
            app.new_task.links.len(),
            1,
            "nothing is offered before a text"
        );
        type_in(&mut app, &ctx, "links", "1");
        hit(&mut app, &ctx, egui::Key::Enter);
        assert_eq!(app.new_task.links.len(), 2);
        hit(&mut app, &ctx, egui::Key::Backspace);
        assert_eq!(app.new_task.links.len(), 1);
        // esc has the server keep what was typed, and the next window is empty and offers it
        assert_eq!(take_draft(), Some(Ask::List));
        hit(&mut app, &ctx, egui::Key::Escape);
        assert_eq!(app.new_task.stage, Stage::Closed);
        let Some(Ask::Keep(body)) = take_draft() else {
            panic!("it is not kept");
        };
        let kept = String::from_utf8(body).unwrap();
        let v: serde_json::Value = serde_json::from_str(&kept).unwrap();
        let key = v["draft"].as_u64().unwrap();
        ctrl_n(&mut app, &ctx);
        assert_eq!(app.new_task.title, "");
        app.new_task.keeps(Ok(format!("[{kept}]")));
        frame(&mut app, &ctx, vec![]);
        let chip = text_at(&mut app, &ctx, "[r/ x").expect("the chip of the kept one");
        click_at(&mut app, &ctx, chip);
        assert_eq!(app.new_task.title, "[r/ x");
        frame(&mut app, &ctx, vec![]);
        assert_eq!(app.new_task.kind, model::Kind::Task);
        app.new_task.kind = model::Kind::Bug;
        frame(&mut app, &ctx, vec![create()]);
        let body: serde_json::Value = serde_json::from_slice(&take_new().unwrap()).unwrap();
        let want = serde_json::json!({"draft": key, "root": "dev/a", "type": "bug", "priority": null, "title": "[r/ x", "desc": "why",
            "tags": ["docs"], "after": [2], "before": [], "cause": [], "groom": false, "model": "", "images": []});
        assert_eq!(body, want);
        // it is sent once
        frame(&mut app, &ctx, vec![create()]);
        assert_eq!(take_new(), None);
        // an error stays in the window with the text
        app.created(Err("tf new: no room\n".into()));
        assert_eq!(app.new_task.stage, Stage::Open);
        assert_eq!(
            (app.new_task.why.as_str(), app.new_task.title.as_str()),
            ("tf new: no room", "[r/ x")
        );
        frame(&mut app, &ctx, vec![create()]);
        assert!(take_new().is_some());
        app.created(Ok("task 9\n".into()));
        assert!(!app.new_task.is_open() && app.new_task.title.is_empty());
        assert_eq!(app.new_task.kind, model::Kind::Task);
        frame(&mut app, &ctx, vec![]);
        assert_eq!(app.selected, None, "it is not in the graph yet");
        let node = r#"{"id":9,"title":"x","state":"draft","root":"dev/a","projects":["dev/a"]},"#;
        let more = ROOTS.replacen("\"nodes\":[", &format!("\"nodes\":[{node}"), 1);
        app.apply(serde_json::from_str(&more).unwrap());
        frame(&mut app, &ctx, vec![]);
        assert_eq!(app.selected, Some(9));
    }

    #[test]
    fn a_click_on_a_priority_sets_it_and_a_second_one_takes_it_off() {
        let ctx = egui::Context::default();
        let mut app = app(ROOTS);
        frame(&mut app, &ctx, vec![]);
        ctrl_n(&mut app, &ctx);
        // the filters of the page have chips of these names too: the window lies over them
        let click = |app: &mut App, text: &str| {
            let at = *texts_at(app, &ctx, text).last().unwrap();
            click_at(app, &ctx, at);
        };
        assert_eq!(app.new_task.priority, None);
        let (bug, low) = (
            texts_at(&mut app, &ctx, "bug"),
            texts_at(&mut app, &ctx, "low"),
        );
        let apart = bug.last().unwrap().y - low.last().unwrap().y;
        assert!(apart.abs() < 3.0, "one row");
        for (text, want) in [
            ("low", Some(model::Priority::Low)),
            ("high", Some(model::Priority::High)),
            ("high", None),
        ] {
            click(&mut app, text);
            assert_eq!(app.new_task.priority, want);
        }
        // a job has none
        click(&mut app, "job");
        click(&mut app, "high");
        assert_eq!(app.new_task.priority, None);
    }

    #[test]
    fn the_proposals_fill_the_title_and_offer_tags_and_links_that_a_click_takes() {
        let ctx = egui::Context::default();
        theme::register(&ctx);
        let mut app = app(ROOTS);
        frame(&mut app, &ctx, vec![]);
        ctrl_n(&mut app, &ctx);
        app.new_task.root = "dev/a".into();
        type_in(
            &mut app,
            &ctx,
            "description",
            "the login page is slow today",
        );
        assert_eq!(take_propose(), None, "it does not rest yet");
        // the time of a frame is the one of the window
        let texts = |app: &mut App, time: f64, events: Vec<egui::Event>| {
            let size = egui::vec2(1600.0, 900.0);
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                time: Some(time),
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                eframe::App::ui(app, ui, &mut eframe::Frame::_new_kittest())
            });
            out.textures_delta.clear();
            let all = out.shapes.iter().filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => {
                    Some((t.galley.text().to_string(), t.visual_bounding_rect()))
                }
                _ => None,
            });
            all.collect::<Vec<_>>()
        };
        texts(&mut app, 100.0, vec![]);
        texts(&mut app, 102.0, vec![]);
        let (round, body) = take_propose().unwrap();
        assert!(body.contains("the login page is slow today"));
        let has = |all: &[(String, egui::Rect)], text: &str| all.iter().any(|t| t.0.contains(text));
        assert!(has(&texts(&mut app, 102.1, vec![]), "proposing a title"));
        let said = r#"{"title":"the login page is slow","tags":["cli"],"links":[{"id":2,"as":"after","sure":82}]}"#;
        // where everything that stays is, whatever comes in
        let fixed = |all: &[(String, egui::Rect)]| {
            let names = [
                "new task",
                "type",
                "description",
                "tags",
                "links",
                "find a task by words or id",
                "images",
                "create",
                "create and groom",
                "cancel",
            ];
            let at = |name: &&str| all.iter().rfind(|t| t.0 == *name).map(|t| t.1.min);
            names.iter().map(at).collect::<Vec<_>>()
        };
        let before = fixed(&texts(&mut app, 102.15, vec![]));
        assert_eq!(
            before.iter().filter(|at| at.is_none()).count(),
            0,
            "{before:?}"
        );
        send(Msg::Proposed(round, Ok(said.into())));
        let all = texts(&mut app, 102.2, vec![]);
        assert_eq!(app.new_task.title, "the login page is slow");
        assert!(app.new_task.tags.is_empty() && app.new_task.links.is_empty());
        assert!(!has(&all, "proposing a title") && has(&all, "82%"));
        assert_eq!(fixed(&all), before);
        let mut time = 103.0;
        // each stays where it is: the second click on the last one gives it back, the third takes it again
        let link = "blocked by 2 b";
        for (chip, links) in [("cli", 0), (link, 1), (link, 0), (link, 1)] {
            let all = texts(&mut app, time, vec![]);
            let at = all.iter().rfind(|t| t.0 == chip).unwrap().1;
            let pos = at.center();
            let button = |pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::default(),
            };
            for event in [egui::Event::PointerMoved(pos), button(true), button(false)] {
                time += 0.05;
                texts(&mut app, time, vec![event]);
            }
            time += 1.0;
            let all = texts(&mut app, time, vec![]);
            assert_eq!(all.iter().rfind(|t| t.0 == chip).unwrap().1, at, "{chip}");
            assert_eq!(app.new_task.links.len(), links);
            assert_eq!(fixed(&all), before, "{chip}");
        }
        // the names an input offers lie over the window, and an error has its room
        type_in(&mut app, &ctx, "links", "a");
        app.new_task.why = "tf new: no room".into();
        app.new_task.desc = "a line\n".repeat(40);
        let all = texts(&mut app, time + 0.1, vec![]);
        assert!(has(&all, "tf new: no room"));
        let mut all = fixed(&all);
        let mut before = before;
        // its hint is gone with the text in it
        (all[5], before[5]) = (None, None);
        assert_eq!(all, before);
        assert_eq!(app.new_task.tags, ["cli"]);
        assert_eq!(app.new_task.links, [(new_task::Link::After, 2)]);
        assert_eq!(take_propose(), None, "the text is the same");
    }

    #[test]
    fn a_file_dropped_on_the_open_window_is_attached_and_one_dropped_on_the_page_is_not() {
        #[derive(Debug)]
        struct File;
        impl egui::DroppedFile for File {
            fn path(&self) -> &std::path::Path {
                std::path::Path::new("shot.gif")
            }
            fn bytes(&self) -> Result<Vec<u8>, String> {
                Ok(b"GIF89a".to_vec())
            }
        }
        let ctx = egui::Context::default();
        let mut app = app(ROOTS);
        let drop_one = |app: &mut App| {
            let size = egui::vec2(1600.0, 900.0);
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                dropped_files: vec![std::sync::Arc::new(File)],
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                eframe::App::ui(app, ui, &mut eframe::Frame::_new_kittest())
            });
            out.textures_delta.clear();
            frame(app, &ctx, vec![]);
        };
        drop_one(&mut app);
        ctrl_n(&mut app, &ctx);
        assert!(app.new_task.images.is_empty());
        drop_one(&mut app);
        let names: Vec<&str> = app
            .new_task
            .images
            .iter()
            .map(|i| i.name.as_str())
            .collect();
        assert_eq!(names, ["shot.gif"]);
        // esc has the server keep it, with its bytes
        assert_eq!(take_draft(), Some(Ask::List));
        hit(&mut app, &ctx, egui::Key::Escape);
        assert!(app.new_task.images.is_empty());
        let Some(Ask::Keep(body)) = take_draft() else {
            panic!("it is not kept");
        };
        assert!(body.ends_with(b"\nGIF89a"));
    }

    #[test]
    fn an_image_of_a_task_is_a_link_and_not_a_part_of_its_text() {
        let mut app = app(
            r#"{"nodes":[{"id":7,"title":"a","state":"todo","body":"why\n\n![a shot](images/17-1.png)"}]}"#,
        );
        app.selected = Some(7);
        let text = drawn_text(|ui| app.panel(ui));
        assert!(text.contains("why") && text.contains("a shot"), "{text}");
        assert!(!text.contains("17-1.png"), "{text}");
        let link = drawn_text(|ui| images_ui(ui, 7, &[("a shot".into(), "17-1.png".into())]));
        assert_eq!(link.trim(), "a shot");
    }

    #[test]
    fn a_project_is_seeded_with_the_defaults_or_what_was_changed() {
        let ctx = egui::Context::default();
        let mut app = app(ROOTS);
        frame(&mut app, &ctx, vec![]);
        let click = |app: &mut App, text: &str| {
            let pos = text_at(app, &ctx, text).unwrap_or_else(|| panic!("no `{text}`"));
            frame(app, &ctx, vec![egui::Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                let click = egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::default(),
                };
                frame(app, &ctx, vec![click]);
            }
            frame(app, &ctx, vec![]);
        };
        let all = || std::iter::from_fn(take_seed).collect::<Vec<_>>();
        let place = |more: serde_json::Value| {
            let mut v = serde_json::json!({"root": "dev/new", "exists": true, "git": false, "tf": false,
                "registered": false, "agents": false, "claude": false, "ignored": false,
                "agents_text": "# new\n", "codegraph": false, "indexed": false, "install": "npm i",
                "set": {"branch": "session", "push": "offer", "merge": "offer", "deploy": "offer",
                    "deploy-commands": "", "instructions": ""}});
            for (key, value) in more.as_object().unwrap() {
                v[key] = value.clone();
            }
            Ok(v.to_string())
        };
        all();
        click(&mut app, "seed a project");
        let [(repos, url, body)] = &all()[..] else {
            panic!("one request");
        };
        assert_eq!((url.as_str(), body.as_str()), ("seed/repos", ""));
        send(Msg::Seeded(
            *repos,
            Ok(r#"[["dev/new","git"],["dev/old","tf"]]"#.into()),
        ));
        frame(&mut app, &ctx, vec![]);
        let stands = |app: &mut App| {
            ["add .tf to .gitignore", "merge", "cancel"].map(|t| text_at(app, &ctx, t).unwrap().y)
        };
        // the first frames only measure
        for _ in 0..10 {
            frame(&mut app, &ctx, vec![]);
        }
        let before = stands(&mut app);
        // nothing is named: nothing is sent
        click(&mut app, "seed");
        assert!(all().is_empty());
        click(&mut app, "dev/new");
        let asked = all();
        let urls: Vec<&str> = asked.iter().map(|a| a.1.as_str()).collect();
        assert_eq!(urls, ["seed/folders?path=dev/new", "seed?path=dev/new"]);
        // the answer to an older request is dropped
        send(Msg::Seeded(asked[1].0 - 2, Err("old".into())));
        send(Msg::Seeded(asked[1].0, place(serde_json::json!({}))));
        frame(&mut app, &ctx, vec![]);
        assert_eq!(stands(&mut app), before, "nothing moves");
        assert!(text_at(&mut app, &ctx, "codegraph index (not installed)").is_some());
        click(&mut app, "seed");
        let sent = |all: Vec<seed::Request>| -> (u64, serde_json::Value) {
            let [(n, url, body)] = &all[..] else {
                panic!("one request: {all:?}");
            };
            assert_eq!(url, "seed");
            (*n, serde_json::from_str(body).unwrap())
        };
        let (n, body) = sent(all());
        let want = serde_json::json!({"path": "dev/new", "git": false, "ignore": false,
            "codegraph": false, "agents": "# new\n", "grow": true, "set": {}});
        assert_eq!(body, want);
        // a refusal keeps the window and the choices
        send(Msg::Seeded(n, Err("no room".into())));
        frame(&mut app, &ctx, vec![]);
        assert!(text_at(&mut app, &ctx, "no room").is_some());
        click(&mut app, "start with the draft `grow the seed`");
        click(&mut app, "the one checked out");
        click(&mut app, "seed");
        let (n, body) = sent(all());
        assert_eq!(body["grow"], false);
        assert_eq!(body["set"], serde_json::json!({"branch": "current"}));
        send(Msg::Seeded(
            n,
            Ok(r#"{"root":"dev/new","task":77,"why":null}"#.into()),
        ));
        frame(&mut app, &ctx, vec![]);
        assert!(!app.seed_project.is_open());
        assert_eq!(app.new_id, Some(77));
        // a project that is there is only registered, or gets the index
        click(&mut app, "seed a project");
        send(Msg::Seeded(all()[0].0, Ok("[[\"dev/old\",\"tf\"]]".into())));
        frame(&mut app, &ctx, vec![]);
        click(&mut app, "dev/old");
        let there =
            serde_json::json!({"root": "dev/old", "git": true, "tf": true, "codegraph": true});
        send(Msg::Seeded(all()[1].0, place(there)));
        frame(&mut app, &ctx, vec![]);
        click(&mut app, "codegraph index");
        click(&mut app, "register");
        let (n, body) = sent(all());
        let want = serde_json::json!({"path": "dev/old", "git": false, "ignore": false,
            "codegraph": true, "agents": null, "grow": false, "set": {}});
        assert_eq!(body, want);
        // the index failed: the window says so, and esc closes it
        send(Msg::Seeded(
            n,
            Ok(r#"{"task":null,"why":"no good"}"#.into()),
        ));
        frame(&mut app, &ctx, vec![]);
        assert!(app.seed_project.is_open());
        let esc = key_with(egui::Key::Escape, egui::Modifiers::NONE);
        frame(&mut app, &ctx, vec![esc]);
        assert!(!app.seed_project.is_open() && all().is_empty());
    }

    #[test]
    fn the_settings_of_a_project_are_read_changed_and_written() {
        let ctx = egui::Context::default();
        let mut app = app(ROOTS);
        app.input.roots.push("~".into());
        frame(&mut app, &ctx, vec![]);
        let click = |app: &mut App, text: &str| {
            let pos = text_at(app, &ctx, text).unwrap_or_else(|| panic!("no `{text}`"));
            frame(app, &ctx, vec![egui::Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                let click = egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::default(),
                };
                frame(app, &ctx, vec![click]);
            }
            frame(app, &ctx, vec![]);
        };
        take_config();
        click(&mut app, "project settings");
        let (round, root, body) = take_config().unwrap();
        assert!(app.input.roots.contains(&root) && root != "~" && body.is_empty());
        assert!(typing() && app.project_settings.is_open());
        frame(&mut app, &ctx, vec![]);
        let places = |app: &mut App| {
            ["current", "save", "cancel", "own instructions"].map(|t| {
                let t = if t == "current" {
                    "the one checked out"
                } else {
                    t
                };
                text_at(app, &ctx, t)
            })
        };
        let before = places(&mut app);
        assert!(before.iter().all(Option::is_some));
        let said = r#"{"path":"/h/app/.claude/skills/tf-app-settings/SKILL.md","written":false,"branch":"session",
            "push":"offer","merge":"offer","deploy":"offer","deploy-commands":"make","instructions":""}"#;
        // the answer to an older request is dropped
        send(Msg::Configured(round - 1, Err("old".into())));
        send(Msg::Configured(round, Ok(said.into())));
        frame(&mut app, &ctx, vec![]);
        assert_eq!(places(&mut app), before);
        // nothing is changed: nothing is written
        click(&mut app, "save");
        assert_eq!(take_config(), None);
        // the keys of the page are text here
        let left = app.left_open;
        let id = egui::Id::unique(("settings", "instructions"));
        ctx.memory_mut(|m| m.request_focus(id));
        frame(&mut app, &ctx, vec![]);
        frame(&mut app, &ctx, vec![typed("[be brief")]);
        assert_eq!(app.left_open, left);
        click(&mut app, "the one checked out");
        click(&mut app, "save");
        let (round, _, body) = take_config().unwrap();
        let body: serde_json::Value = serde_json::from_str(&body).unwrap();
        let set = serde_json::json!({"branch": "current", "instructions": "[be brief"});
        assert_eq!(body, serde_json::json!({"root": root, "set": set}));
        // a refusal keeps the window and what was typed, and moves nothing
        send(Msg::Configured(
            round,
            Err("line 9: `push` is there twice".into()),
        ));
        frame(&mut app, &ctx, vec![]);
        assert!(text_at(&mut app, &ctx, "line 9: `push` is there twice").is_some());
        assert_eq!(places(&mut app), before);
        click(&mut app, "save");
        let (round, ..) = take_config().unwrap();
        send(Msg::Configured(round, Ok(said.into())));
        frame(&mut app, &ctx, vec![]);
        assert!(!app.project_settings.is_open());
        // esc closes it, and nothing is asked
        click(&mut app, "project settings");
        assert!(take_config().is_some());
        let esc = key_with(egui::Key::Escape, egui::Modifiers::NONE);
        frame(&mut app, &ctx, vec![esc]);
        assert!(!app.project_settings.is_open() && take_config().is_none());
    }

    #[test]
    fn a_new_task_is_for_the_project_in_view_else_of_the_selected_task() {
        let ctx = egui::Context::default();
        let mut app = app(ROOTS);
        frame(&mut app, &ctx, vec![]);
        for (id, root) in [(1, "dev/a"), (2, "dev/b")] {
            let areas = app.project_areas();
            let area = areas.iter().find(|(p, _)| p == root).unwrap().1;
            // whether the areas are drawn or not
            app.settings.project_areas = id == 1;
            let size = egui::vec2(1600.0, 900.0);
            frame(&mut app, &ctx, vec![]);
            let mut got = String::new();
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                // a small canvas over the middle of that area
                let size = egui::vec2(60.0, 40.0);
                let near = egui::Rect::from_center_size(ui.max_rect().center(), size);
                let mut meta = MetadataFrame::new(None).load(ui);
                meta.zoom = 1.0;
                meta.pan = size / 2.0 - area.center().to_vec2();
                meta.save(ui);
                got = app.main_project(ui, near);
            });
            out.textures_delta.clear();
            assert_eq!(got, root);
        }
        // no area in the tab of the tags
        app.set_view(View::Tags);
        app.selected = Some(2);
        ctrl_n(&mut app, &ctx);
        assert_eq!(app.new_task.root, "dev/b");
    }

    const TAGS: &str = r#"{"nodes":[
        {"id":1,"title":"a","state":"todo","tags":["ui"],"projects":["/x"]},
        {"id":2,"title":"b","state":"todo","tags":["ui","list"],"projects":["/y"]}],
        "sessions":[{"id":1,"root":"p","tasks":[{"id":1}]},{"id":2,"root":"p","tasks":[{"id":2}]}]}"#;

    #[test]
    fn the_keys_open_the_search_of_a_bar_and_esc_closes_only_it() {
        let ctx = egui::Context::default();
        let mut app = app(TAGS);
        frame(&mut app, &ctx, vec![]);
        app.focus_on(2, 0.0);
        frame(&mut app, &ctx, vec![]);
        slash(&mut app, &ctx);
        assert_eq!(open(&app), Some((Of::Tasks, By::Text)));
        assert_eq!(app.filters.text.query, "", "the slash is not typed");
        ctrl_slash(&mut app, &ctx);
        assert_eq!(open(&app), Some((Of::Sessions, By::Text)));
        frame(&mut app, &ctx, vec![typed("b/r")]);
        assert_eq!(app.session_text.query, "b/r");
        hit(&mut app, &ctx, egui::Key::Escape);
        assert_eq!(open(&app), None);
        assert_eq!(app.session_text.query, "", "a text that is not kept goes");
        assert_eq!(one(&app), Some(2), "the focus is not touched");
        hit(&mut app, &ctx, egui::Key::Escape);
        assert_eq!(one(&app), None, "the next one ends the focus");
        // the same for a replay, here one that waits long for its next task
        app.replay = Some(Replay {
            order: vec![1, 2],
            shown: 1,
            next_at: 1e9,
            set: app.filters.cut(),
        });
        slash(&mut app, &ctx);
        assert!(app.replay.is_some());
        hit(&mut app, &ctx, egui::Key::Escape);
        assert!(app.overlay.is_none() && app.replay.is_some());
        // with the bars hidden it opens too
        (app.left_open, app.right_open) = (false, false);
        slash(&mut app, &ctx);
        assert_eq!(open(&app), Some((Of::Tasks, By::Text)));
    }

    #[test]
    fn a_prefix_switches_the_mode_and_backspace_in_the_empty_input_goes_back() {
        for of in [Of::Tasks, Of::Sessions] {
            let ctx = egui::Context::default();
            let mut app = app(TAGS);
            frame(&mut app, &ctx, vec![]);
            app.click(1, false);
            app.open_overlay(of);
            frame(&mut app, &ctx, vec![]);
            frame(&mut app, &ctx, vec![typed(":")]);
            assert_eq!(app.selected, Some(1), "a lone colon filters nothing");
            frame(&mut app, &ctx, vec![typed("p")]);
            assert_eq!(open(&app), Some((of, By::Projects)));
            assert_eq!(app.pick(of, By::Text).query, "");
            assert_eq!(app.pick(of, By::Projects).query, "");
            frame(&mut app, &ctx, vec![typed(":t li")]);
            assert_eq!(open(&app), Some((of, By::Tags)));
            assert_eq!(app.pick(of, By::Tags).query, "li");
            hit(&mut app, &ctx, egui::Key::Backspace);
            hit(&mut app, &ctx, egui::Key::Backspace);
            assert_eq!(open(&app), Some((of, By::Tags)));
            hit(&mut app, &ctx, egui::Key::Backspace);
            assert_eq!(open(&app), Some((of, By::Text)));
        }
    }

    #[test]
    fn enter_opens_a_level_of_a_text_or_takes_a_name_and_closes_the_empty_input() {
        let ctx = egui::Context::default();
        let mut app = app(TAGS);
        frame(&mut app, &ctx, vec![]);
        slash(&mut app, &ctx);
        // the text and the enter of one frame go together
        let enter = key_with(egui::Key::Enter, egui::Modifiers::NONE);
        frame(&mut app, &ctx, vec![typed("Zzz"), enter.clone()]);
        assert_eq!(
            (app.filters.text.query.as_str(), open(&app).is_some()),
            ("Zzz", true)
        );
        assert!(app.notice.is_some() && app.levels.shown().is_empty());
        app.filters.text.query.clear();
        frame(&mut app, &ctx, vec![]);
        frame(&mut app, &ctx, vec![typed("B"), enter]);
        assert!(open(&app).is_none() && app.filters.cut().is_empty());
        assert_eq!(app.levels.data(), Some(&HashSet::from([2])));
        // in the empty input for the tags the closest name is taken with no arrow
        slash(&mut app, &ctx);
        frame(&mut app, &ctx, vec![typed(":t")]);
        frame(&mut app, &ctx, vec![typed("lis")]);
        hit(&mut app, &ctx, egui::Key::Enter);
        let tags = |app: &App| app.filters.tags.sel.iter().cloned().collect::<Vec<_>>();
        assert_eq!(tags(&app), ["list"]);
        // the arrows choose one, and none again above the first
        hit(&mut app, &ctx, egui::Key::ArrowDown);
        hit(&mut app, &ctx, egui::Key::ArrowUp);
        assert_eq!(app.overlay.unwrap().at, None);
        hit(&mut app, &ctx, egui::Key::ArrowDown);
        hit(&mut app, &ctx, egui::Key::ArrowDown);
        assert_eq!(app.overlay.unwrap().at, Some(0), "there is one name left");
        hit(&mut app, &ctx, egui::Key::Enter);
        assert_eq!(tags(&app), ["list", "ui"]);
        // a name that does not exist is not taken
        frame(&mut app, &ctx, vec![typed("zzz")]);
        hit(&mut app, &ctx, egui::Key::Enter);
        assert_eq!((tags(&app).len(), app.overlay.is_some()), (2, true));
        app.filters.tags.query.clear();
        hit(&mut app, &ctx, egui::Key::Enter);
        assert_eq!(open(&app), None);
        let (_, cut) = app.levels.cuts().last().unwrap();
        assert_eq!(cut.tags.of().len(), 2, "both are one level");
        assert!(tags(&app).is_empty());
    }

    #[test]
    fn the_link_opens_the_search_and_a_click_beside_it_closes_it() {
        let ctx = egui::Context::default();
        let mut app = app(TAGS);
        for _ in 0..3 {
            frame(&mut app, &ctx, vec![]);
        }
        // the link of the sessions stands at the top of the left bar
        let mut y = 8.0;
        while app.overlay.is_none() && y < 60.0 {
            click_at(&mut app, &ctx, egui::pos2(20.0, y));
            y += 4.0;
        }
        assert_eq!(open(&app), Some((Of::Sessions, By::Text)));
        // a click in it keeps it, and the input keeps the keyboard
        click_at(&mut app, &ctx, egui::pos2(60.0, 20.0));
        frame(&mut app, &ctx, vec![typed("x")]);
        assert_eq!(app.session_text.query, "x");
        click_at(&mut app, &ctx, egui::pos2(700.0, 850.0));
        assert_eq!(open(&app), None);
    }

    #[test]
    fn a_bar_shows_the_values_as_chips_and_a_click_takes_one_out() {
        let mut app = app(TAGS);
        app.filters.tags.sel = BTreeSet::from(["list".to_string(), "ui".to_string()]);
        app.filters.tags.all = true;
        app.filters.text.sel = BTreeSet::from(["one".to_string()]);
        let texts = click_text("ui ×", |ui| app.filters_ui(ui));
        let has = |t: &str| texts.iter().any(|(text, _)| text == t);
        assert!(has("search") && has("one ×") && has("list ×") && !has("ui ×"));
        assert!(!has("and"), "one value has no mode");
        assert_eq!(app.filters.tags.sel, BTreeSet::from(["list".to_string()]));
        app.session_tags.sel = BTreeSet::from(["list".to_string(), "ui".to_string()]);
        app.session_tags.all = true;
        assert!(drawn_text(|ui| app.sessions_ui(ui)).contains("and"));
        // both tags are of the session 2 only, any of them of both
        let ids = |app: &App| {
            let [running, ..] = app.visible_sessions();
            running.iter().map(|s| s.id).collect::<Vec<_>>()
        };
        assert_eq!(ids(&app), [2]);
        app.session_tags.all = false;
        assert_eq!(ids(&app), [1, 2]);
        assert_eq!(
            session_tag_counts(&app.input),
            BTreeMap::from([("list", 1), ("ui", 2)])
        );
    }

    #[test]
    fn a_click_on_a_chip_of_the_details_opens_a_level_of_it() {
        let mut app = app(TAGS);
        app.click(2, false);
        app.filter_by_tag("ui".into(), 1.0);
        assert_eq!(app.levels.data(), Some(&HashSet::from([1, 2])));
        assert_eq!(app.selected, None);
        app.filter_by_project("/y".into(), 2.0);
        assert_eq!(app.levels.data(), Some(&HashSet::from([2])));
        // one that finds nothing there opens nothing, and the page says so
        app.click(2, false);
        app.filter_by_project("/x".into(), 3.0);
        assert_eq!((app.levels.shown().len(), app.selected), (2, Some(2)));
        assert!(app.notice.is_some());
        // the chips of the levels are in the bar: a click takes the first back, with the one above
        click_text("ui ×", |ui| app.filters_ui(ui));
        assert!(app.levels.shown().is_empty() && app.filters.cut().is_empty());
    }

    /// A session with the tasks 1 and 2 that plans: it proposes p1 (after 2), p2 (after p1)
    /// and p3, which is declined, and asks q1.
    /// The words a frame of the page draws with `draw`.
    fn drawn_text(draw: impl FnOnce(&mut egui::Ui)) -> String {
        fn of(s: &egui::Shape, out: &mut String) {
            match s {
                egui::Shape::Text(t) => out.push_str(&format!("{}\n", t.galley.text())),
                egui::Shape::Vec(v) => v.iter().for_each(|s| of(s, out)),
                _ => {}
            }
        }
        let size = egui::vec2(400.0, 2000.0);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            ..Default::default()
        };
        let mut draw = Some(draw);
        let mut out = egui::Context::default().run_ui(input, |ui| {
            if let Some(draw) = draw.take() {
                draw(ui);
            }
        });
        out.textures_delta.clear();
        let mut text = String::new();
        out.shapes.iter().for_each(|s| of(&s.shape, &mut text));
        text
    }

    #[test]
    fn the_plan_button_is_there_only_when_it_can_plan_and_the_reason_is_there_without_it() {
        let mut app = app(FOUR);
        app.input.nodes[2].noplay = "done: only an open task is played".into();
        app.input.nodes[1].noplay = "locked: a task of the running session 7".into();
        for (id, why) in [(3, "done: only"), (2, "locked: a task")] {
            app.selected = Some(id);
            let text = drawn_text(|ui| app.panel(ui));
            assert!(!text.contains("\nplan\n"), "{text}");
            assert!(text.contains(why), "{text}");
        }
        // a multiselect: none of them, then one of two
        app.multi = BTreeSet::from([2, 3]);
        let text = drawn_text(|ui| app.panel(ui));
        assert!(!text.contains("\nplan\n") && text.contains("2 tasks picked"));
        assert!(text.contains("done: only") && text.contains("locked: a task"));
        app.multi = BTreeSet::from([1, 3]);
        let text = drawn_text(|ui| app.panel(ui));
        assert!(text.contains("plan 1 of 2 tasks"), "{text}");
    }

    /// The draft 1 with a tag of its own and the task 2 of the backlog, both groomed, and the ready task 3.
    fn groomed(state: &str, more: &str) -> App {
        let session = |id: u64| {
            format!(
                r#"{{"id":{id},"tasks":[{{"id":{id}}}],"advice":{{"model":"m-small","size":"small","why":"one place"}},
                "next":"groom","groomings":[{{"id":{id},"state":"{state}","n":1,"backlog":{},"why":"3 did a part"{more}}}]}}"#,
                id == 2
            )
        };
        let plan = |id: u64| {
            format!(
                r#"{{"session":{id},"drafts":[{{"id":{id},"title":"clear","type":"bug","tags":["old","ui"],"after":["3"],"desc":"text"}}],
                "questions":[{{"key":"q1","card":{0},"text":"{id}: which one?","awaits":"page"}},
                {{"key":"q2","card":{1},"text":"{id}: how far?","awaits":"page","options":[{{"label":"all of it"}},{{"label":"a part"}}]}}]}}"#,
                id * 10 + 1,
                id * 10 + 2
            )
        };
        app(&format!(
            r#"{{"nodes":[{{"id":1,"title":"raw","state":"draft","tags":["old"],"attached":1}},
            {{"id":2,"title":"b","state":"backlog"}},{{"id":3,"title":"c","state":"todo"}}],
            "models":{MODELS},"sessions":[{},{}],"plans":[{},{}]}}"#,
            session(1),
            session(2),
            plan(1),
            plan(2)
        ))
    }

    fn requests() -> Vec<(String, String)> {
        take_grooming()
    }

    #[test]
    fn the_groom_button_is_there_for_what_the_ui_says_and_starts_with_a_model() {
        let mut app = app(FOUR);
        app.input.nodes[1].groom = true;
        app.input.nodes[3].groom = true;
        app.input.nodes[3].state = model::State::Draft;
        app.input.nodes[1].noplay = "backlog: not open".into();
        let mut text = |ids: &[u64]| {
            app.multi = ids.iter().copied().collect();
            app.selected = Some(ids[0]);
            drawn_text(|ui| app.panel(ui))
        };
        assert!(!text(&[1]).contains("groom"));
        // beside the plan button, and without it
        let both = text(&[4]);
        assert!(
            both.contains("\nplan\n") && both.contains("groom\n"),
            "{both}"
        );
        let one = text(&[2]);
        assert!(
            !one.contains("\nplan\n") && one.contains("groom\n"),
            "{one}"
        );
        assert!(text(&[2, 4]).contains("groom 2 tasks"));
        assert!(text(&[1, 2, 4]).contains("groom 2 of 3 tasks"));
        // the click opens the list of the models, and a click on one starts
        app.input.models = serde_json::from_str(MODELS).unwrap();
        requests();
        let groom = "groom 2 of 3 tasks";
        click_text(groom, |ui| app.panel(ui));
        assert_eq!(requests(), []);
        for (name, id) in [("default", ""), ("Small 5", "m-small")] {
            click_all(&[groom, name], |ui| app.panel(ui));
            let path = format!("grooming?model={id}");
            assert_eq!(requests(), [(path, "2 4".to_string())]);
        }
        assert_eq!(take_groom(), None);
        // the button closes it again, and so does the one of the plan
        app.multi = BTreeSet::from([4]);
        app.selected = Some(4);
        let list = "groom with";
        let has = |all: Vec<(String, egui::Rect)>| all.iter().any(|(t, _)| t == list);
        assert!(has(click_all(&["groom"], |ui| app.panel(ui))));
        assert!(!has(click_all(&["groom", "groom"], |ui| app.panel(ui))));
        assert!(!has(click_all(&["groom", "plan"], |ui| app.panel(ui))));
    }

    #[test]
    fn a_draft_and_the_backlog_are_edited_and_a_todo_is_groomed_again() {
        let mut app = app(FOUR);
        for t in &mut app.input.nodes {
            t.groom = t.id != 3;
            t.regroom = t.state == model::State::Todo;
        }
        app.input.nodes[1].body = "old\n\ntext".into();
        let mut text = |id: u64| {
            app.selected = Some(id);
            drawn_text(|ui| app.panel(ui))
        };
        let (open, backlog, done) = (text(1), text(2), text(3));
        assert!(
            open.contains("regroom\n") && !open.contains("edit\n"),
            "{open}"
        );
        assert!(backlog.contains("groom\n") && backlog.contains("edit\n"));
        assert!(!backlog.contains("regroom"), "{backlog}");
        assert!(!done.contains("groom") && !done.contains("edit\n"));
        // an open task among others is not groomed by the click for all
        app.multi = BTreeSet::from([1, 2]);
        assert!(drawn_text(|ui| app.panel(ui)).contains("groom 1 of 2 tasks"));
        app.multi.clear();
        requests();
        // the form of an edit has the texts as they are, and sends nothing before they are others
        app.selected = Some(2);
        click_all(&["edit", "save"], |ui| app.panel(ui));
        assert_eq!(requests(), []);
        let form = app.forms.get_mut(&2).unwrap();
        assert_eq!(
            (form.title.as_str(), form.text.as_str()),
            ("b", "old\n\ntext")
        );
        form.title = " new ".into();
        click_text("save", |ui| app.panel(ui));
        let sent = requests();
        assert_eq!(sent[0].0, "task/2/edit");
        let body: serde_json::Value = serde_json::from_str(&sent[0].1).unwrap();
        let want = serde_json::json!({"title": "new", "desc": "old\n\ntext", "was_title": "b", "was_desc": "old\n\ntext"});
        assert_eq!(body, want);
        // it is sent once; a refusal keeps what was typed, and the task that is written closes it
        click_text("save", |ui| app.panel(ui));
        assert_eq!(requests(), []);
        let answer = |app: &mut App, id: u64, why: &str| {
            send(Msg::GroomRefused(id, why.into()));
            app.take_messages();
        };
        answer(&mut app, 2, "changed since");
        assert!(drawn_text(|ui| app.panel(ui)).contains("changed since"));
        assert_eq!(app.forms[&2].title, " new ");
        click_text("save", |ui| app.panel(ui));
        assert_eq!(requests().len(), 1);
        answer(&mut app, 2, "");
        assert!(app.forms.is_empty());
        // the words for a todo, with the model that is picked
        app.input.models = serde_json::from_str(MODELS).unwrap();
        app.selected = Some(1);
        click_all(&["regroom", "groom again"], |ui| app.panel(ui));
        assert_eq!(requests(), [], "it says nothing yet");
        app.forms.get_mut(&1).unwrap().text = "say why\n".into();
        click_all(&["Small 5", "groom again"], |ui| app.panel(ui));
        let want = ("grooming/1/regroom?model=m-small", "say why");
        assert_eq!(requests(), [(want.0.to_string(), want.1.to_string())]);
        answer(&mut app, 1, "");
        click_all(&["regroom", "cancel"], |ui| app.panel(ui));
        assert!(app.forms.is_empty() && requests().is_empty());
    }

    #[test]
    fn the_view_of_a_grooming_says_how_far_it_is() {
        let card = |state: &str, more: &str, i: usize| {
            let app = groomed(state, more);
            let s = app.input.sessions[i].clone();
            drawn_text(|ui| app.next_ui(ui, &s, "summary", None))
        };
        // while it runs: what it said so far, and a way out
        let runs = card("runs", "", 0);
        assert!(runs.contains("groom\n") && runs.contains("ui\n") && runs.contains("3 c\n"));
        // the buttons are there already, where they will be
        for part in ["discard", "accept as is", "groom again", "blocks\nnone\n"] {
            assert!(runs.contains(part), "no `{part}` in {runs}");
        }
        let draft = card("ready", "", 0);
        for part in [
            "clear",
            "text",
            "type\ntask\nbug\nquestion\n",
            "ui ×",
            "3 c ×",
            "3 did a part",
            "recommended for the planning: Small 5 · small · one place",
            "accept as is",
            "groom again",
            "discard",
        ] {
            assert!(draft.contains(part), "no `{part}` in {draft}");
        }
        assert!(!draft.contains("rip") && !draft.contains("not written yet"));
        // the backlog: the owner chooses, and one is recommended when the model says so
        let backlog = card("ready", r#","verdict":"rip""#, 1);
        for part in ["keep in backlog", "move to todo", "rip\nrecommended\n"] {
            assert!(backlog.contains(part), "no `{part}` in {backlog}");
        }
        assert_eq!(backlog.matches("recommended\n").count(), 1);
        let writing = card("writing", "", 0);
        assert!(writing.contains("is written to tf.md"));
        let failed = card("failed", r#","failed":"no answer""#, 0);
        assert!(failed.contains("no answer") && failed.contains("groom again"));
        // the model that was picked is named, and stays for the next try until another one is
        let named = r#","model":"m-small""#;
        assert!(card("runs", named, 0).contains("groom · Small 5\n"));
        assert!(runs.contains("groom\n") && !runs.contains("groom · Small 5"));
        let again = |texts: &[&str]| {
            let app = groomed("ready", named);
            let s = app.input.sessions[0].clone();
            requests();
            click_all(texts, |ui| app.next_ui(ui, &s, "summary", None));
            requests()
        };
        let to = |id: &str| [(format!("grooming/1/1/again?model={id}"), String::new())];
        assert_eq!(again(&["groom again"]), to("m-small"));
        assert_eq!(again(&["Big 5", "groom again"]), to("m-big"));
        assert_eq!(again(&["default", "groom again"]), to(""));
    }

    #[test]
    fn what_follows_the_form_of_a_grooming_stands_under_it() {
        for state in ["runs", "ready", "failed"] {
            let app = groomed(state, "");
            for s in &app.input.sessions {
                let texts = ["discard", "caused by", "after it"];
                let at = stands(&texts, |ui| {
                    app.next_ui(ui, s, "summary", None);
                    ui.label("after it");
                });
                assert!(at[0].bottom() < at[1].top(), "{state}: {at:?}");
                assert!(at[1].bottom() < at[2].top(), "{state}: {at:?}");
            }
        }
    }

    #[test]
    fn what_the_owner_corrects_goes_before_the_acceptance() {
        let app = groomed("ready", "");
        let s = app.input.sessions[0].clone();
        let mut draw = |ui: &mut egui::Ui| app.next_ui(ui, &s, "summary", None);
        requests();
        click_text("accept as is", &mut draw);
        let accept = ("grooming/1/1/accept".to_string(), "todo".to_string());
        assert_eq!(requests(), std::slice::from_ref(&accept));
        // a dropped chip is sent at once, with the rest as it is
        click_text("old ×", &mut draw);
        let body = "task: 1\ntype: bug\ntitle: clear\ntag: ui\nafter: 3\n\ntext";
        assert_eq!(
            requests(),
            [("grooming/1/1/edit".to_string(), body.to_string())]
        );
        // another type is sent at once too, and a proposed one is written only then
        click_text("question", &mut draw);
        let other = body
            .replace("bug", "question")
            .replace("tag: ui", "tag: old\ntag: ui");
        assert_eq!(requests(), [("grooming/1/1/edit".to_string(), other)]);
        let suggests = groomed("ready", r#","fits":"question""#);
        let suggests = &suggests.input.sessions[0];
        let text = drawn_text(|ui| app.next_ui(ui, suggests, "summary", None));
        assert!(text.contains("suggested: question"), "{text}");
        assert!(!drawn_text(&mut draw).contains("suggested"));
        click_text("accept as is", |ui| {
            app.next_ui(ui, suggests, "summary", None)
        });
        assert_eq!(requests(), std::slice::from_ref(&accept));
        // a title that was typed
        let typed = |ui: &mut egui::Ui| {
            let id = egui::Id::unique(("groomed", "summary", 1u64, s.at, 1u64)).with("title");
            ui.data_mut(|d| d.insert_temp(id, "mine  now".to_string()));
            app.next_ui(ui, &s, "summary", None)
        };
        click_text("accept as is", typed);
        let edit = body
            .replace("clear", "mine now")
            .replace("tag: ui", "tag: old\ntag: ui");
        assert_eq!(
            requests(),
            [("grooming/1/1/edit".to_string(), edit), accept]
        );
        click_text("discard", &mut draw);
        assert_eq!(requests()[0].0, "grooming/1/1/discard");
        // why the server did not take it is on the card, and goes with the result
        let mut refused = groomed("ready", "");
        refused.groom_refused = Some((1, "no such tag".into()));
        let text = drawn_text(|ui| refused.next_ui(ui, &s, "summary", None));
        assert!(text.contains("no such tag"), "{text}");
        refused.apply(groomed("runs", "").input);
        assert_eq!(refused.groom_refused, None);
        // the server started again and gives its first result once more: nothing of the old one is left
        let ctx = egui::Context::default();
        let mut later = groomed("ready", "");
        later.input.sessions[0].at = 9;
        later.input.plans[0].drafts[0].title = "fresh".into();
        for app in [&app, &later] {
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                app.next_ui(ui, &app.input.sessions[0], "summary", None)
            });
            out.textures_delta.clear();
        }
        let kept = |at: u64| {
            let id = egui::Id::unique(("groomed", "summary", 1u64, at, 1u64)).with("title");
            ctx.data(|d| d.get_temp::<String>(id)).unwrap()
        };
        assert_eq!((kept(0), kept(9)), ("clear".into(), "fresh".into()));
        let b = app.input.sessions[1].clone();
        click_text("keep in backlog", |ui| app.next_ui(ui, &b, "summary", None));
        assert_eq!(
            requests(),
            [("grooming/2/2/accept".to_string(), "backlog".to_string())]
        );
    }

    #[test]
    fn the_way_on_of_a_grooming_is_the_green_button() {
        let mut app = groomed("ready", "");
        let s = app.input.sessions[0].clone();
        // the texts on a green ground, when `field` of the result has `words` in it
        let green = |app: &App, field: egui::Id, words: &str| {
            let ctx = egui::Context::default();
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                ui.data_mut(|d| d.insert_temp(field, words.to_string()));
                app.next_ui(ui, &s, "summary", None)
            });
            out.textures_delta.clear();
            let fills = out.shapes.iter().filter_map(|s| match &s.shape {
                egui::Shape::Rect(r) if r.fill == colors().green => Some(r.rect),
                _ => None,
            });
            let fills: Vec<_> = fills.collect();
            let texts = out.shapes.iter().filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => {
                    let at = t.visual_bounding_rect().center();
                    let on = fills.iter().any(|r| r.contains(at));
                    on.then(|| t.galley.text().to_string())
                }
                _ => None,
            });
            let ways = [
                "accept as is",
                "groom again",
                "groom again with the answers",
            ];
            texts
                .filter(|t| ways.contains(&t.as_str()))
                .collect::<Vec<_>>()
        };
        let words = egui::Id::unique(("groom again", "summary", 1u64));
        assert_eq!(green(&app, words, " "), ["accept as is"]);
        assert_eq!(green(&app, words, "shorter"), ["groom again"]);
        app.input.plans[0].questions[0].answer = "the first".into();
        let again = ["groom again with the answers"];
        assert_eq!(green(&app, words, " "), again);
    }

    #[test]
    fn the_input_is_over_one_row_of_buttons_with_the_way_on_first() {
        // the names of `names` from left to right, all of them in one row under the input and over the models
        let row = |id: egui::Id,
                   words: &str,
                   names: &[&str],
                   width: f32,
                   draw: &dyn Fn(&mut egui::Ui)| {
            let ctx = egui::Context::default();
            let size = egui::vec2(width, 2000.0);
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                ..Default::default()
            };
            ctx.data_mut(|d| d.insert_temp(id, words.to_string()));
            let mut out = ctx.run_ui(input, |ui| draw(ui));
            out.textures_delta.clear();
            let texts = out.shapes.iter().filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => {
                    Some((t.galley.text().to_string(), t.visual_bounding_rect()))
                }
                _ => None,
            });
            let texts: Vec<_> = texts.collect();
            let at = |name: &str| texts.iter().find(|t| t.0 == name).map(|t| t.1);
            let field = if words.is_empty() {
                "what to change"
            } else {
                words
            };
            let (field, models) = (at(field).unwrap(), at("model").unwrap());
            let found = names.iter().filter_map(|n| Some((n.to_string(), at(n)?)));
            let mut found: Vec<_> = found.collect();
            found.sort_by(|a, b| a.1.min.x.total_cmp(&b.1.min.x));
            let y = found[0].1.center().y;
            for (name, r) in &found {
                assert!((r.center().y - y).abs() < 3.0, "`{name}` is in another row");
                assert!(r.max.x < width, "`{name}` is cut");
                assert!(field.max.y < r.min.y && r.max.y < models.min.y, "`{name}`");
            }
            found.into_iter().map(|f| f.0).collect::<Vec<_>>()
        };
        let with = "groom again with the answers";
        let ways = ["accept as is", "groom again", with, "discard"];
        let mut app = groomed("ready", "");
        let id = |session: u64| egui::Id::unique(("groom again", "summary", session));
        let groom = |app: &App, at: usize, words: &str| {
            let s = &app.input.sessions[at];
            // the least width of the bar, without its margins
            let width = DETAILS_MIN - 20.0;
            let draw = |ui: &mut egui::Ui| app.next_ui(ui, s, "summary", None);
            row(id(s.id), words, &ways, width, &draw)
        };
        assert_eq!(
            groom(&app, 0, ""),
            ["accept as is", "groom again", "discard"]
        );
        assert_eq!(
            groom(&app, 0, "shorter"),
            ["groom again", "accept as is", "discard"]
        );
        assert_eq!(groom(&app, 1, ""), ["groom again", "discard"]);
        app.input.plans[0].questions[0].answer = "the first".into();
        assert_eq!(groom(&app, 0, ""), [with, "accept as is", "discard"]);
        // a plan that waits for its approval has the same layout
        let s: model::Session = serde_json::from_str(
            r#"{"id":9,"tasks":[{"id":1}],"approve":true,"mode":"plan ready"}"#,
        )
        .unwrap();
        let (start, keep) = ("▶ start implementation", "keep planning");
        let plan = |words: &str| {
            let id = egui::Id::unique(("keep planning", "summary", 9u64));
            let names = [start, keep, "queue", "save as plan", "answer in terminal"];
            row(id, words, &names, 700.0, &|ui| {
                app.approve_ui(ui, &s, "summary")
            })
        };
        let rest = ["queue", "save as plan", "answer in terminal"];
        assert_eq!(plan(""), [&[start, keep][..], &rest].concat());
        assert_eq!(plan("smaller"), [&[keep, start][..], &rest].concat());
        take_plan();
        let clicks = |name: &str| {
            click_text(name, |ui| app.approve_ui(ui, &s, "summary"));
            take_plan()
        };
        assert_eq!(clicks(keep), [(9, "keep", String::new())]);
        assert_eq!(clicks("save as plan"), [(9, "save", String::new())]);
    }

    #[test]
    fn a_question_of_a_grooming_looks_and_is_answered_as_one_of_a_plan() {
        let mut app = groomed("ready", "");
        let s = app.input.sessions[0].clone();
        let card = |app: &App| drawn_text(|ui| app.session_block(ui, &s, &mut None, &mut None));
        // the card of the session has one line for it, and nothing to type or to press
        let text = card(&app);
        assert!(
            text.contains("groom · 2 of 2 questions await your answer\n"),
            "{text}"
        );
        for part in ["which one?", "accept as is", "what to change", "discard"] {
            assert!(!text.contains(part), "`{part}` in {text}");
        }
        // the view of the session lists them, and the right bar has the options
        let view = drawn_text(|ui| app.session_summary_ui(ui, &s));
        assert!(view.contains("2 await your answer") && view.contains("which one?"));
        take_plan();
        let q = app.input.plans[0].questions[1].clone();
        let drawn = click_text("a part", |ui| app.question_ui(ui, 1, &q, 1));
        assert!(!drawn.iter().any(|(t, _)| t.contains("terminal")));
        assert_eq!(take_plan(), [(1, "answer", "q2 a part".to_string())]);
        // the view has them too, beside the result
        let drawn = click_text("all of it", |ui| app.session_summary_ui(ui, &s));
        assert!(!drawn.iter().any(|(t, _)| t.contains("terminal")));
        assert_eq!(take_plan(), [(1, "answer", "q2 all of it".to_string())]);
        // one is answered: `again` sends the words only, for the ui has the answers
        let q = &mut app.input.plans[0].questions[1];
        (q.answer, q.awaits, q.change) = ("a part".into(), model::Awaits::No, true);
        assert!(card(&app).contains("groom · 1 of 2 questions await your answer\n"));
        requests();
        click_text("groom again with the answers", |ui| {
            app.next_ui(ui, &s, "summary", None)
        });
        assert_eq!(
            requests(),
            [("grooming/1/1/again?model=".into(), String::new())]
        );
        app.input.plans[0].questions[0].answer = "x".into();
        assert!(card(&app).contains("groom · ready: open it to accept\n"));
        // the view of the task has the questions beside its result
        let view = drawn_text(|ui| app.next_ui(ui, &s, "task", Some(1)));
        assert!(view.contains("how far?") && view.contains("answered"));
    }

    #[test]
    fn a_link_of_a_rework_is_dashed_and_one_of_the_file_is_not() {
        let mut app = groomed("runs", "");
        app.input.edges.push((1, 2));
        let shafts = |from: u64, to: u64| {
            let wire = route::Wire {
                from,
                to,
                points: vec![(0.0, 0.0), (200.0, 0.0)],
                bridge: false,
            };
            let mut out = Vec::new();
            let area = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 100.0));
            app.wire_shapes(
                &[wire],
                app.lit(),
                &MetadataFrame::new(None),
                area,
                &mut out,
            );
            // the last one is the head
            out.len() - 1
        };
        assert!(app.input.new_links.contains(&(3, 1)));
        assert_eq!(shafts(1, 2), 1);
        assert!(shafts(3, 1) > 3);
    }

    #[test]
    fn a_session_shows_what_it_used_and_its_tf_commands_folded() {
        let mut app = app(TWO);
        let json = r#"{"id":1,"stats":[[["opus-5-6",60,1000,2000,30,4000000,0]],
            [["haiku-5-5",0,200,0,20,120000,0],["opus-5-6",3600,300,0,50,0,1]]],"log":1,
            "skills":[["tf-dev-mr",60,900,2000,30,4000000,0,2,true],["tf",0,0,0,0,0,0,1,false],["",3600,300,0,50,0,1,0,false]],
            "code":[["explore",4,3,12000],["guide",1,0,900]],
            "service":[["haiku-5-5",9,100,0,10,10000,0]],"tasks":[{"id":1,"status":"working"}]}"#;
        let s: model::Session = serde_json::from_str(json).unwrap();
        app.input.sessions = vec![s.clone()];
        let card = drawn_text(|ui| app.session_card(ui, &s, &mut None));
        assert!(card.contains("1h 01m · 3.7k tokens · +$4.13?"), "{card}");
        let entry = r#"[{"pos":1,"at":5,"kind":"tf","head":"","text":"a skill\n","tf":{"goal":"See the skills",
            "mixed":false,"size":8,"calls":[{"line":"tf skills","what":"find the custom skills"}]}},
            {"pos":2,"at":6,"kind":"tf","head":"","text":"","tf":{"goal":"","mixed":true,"size":90,
            "calls":[{"line":"tf roots","what":"list the projects"}]}}]"#;
        app.log = Some((1, serde_json::from_str(entry).unwrap()));
        // the first frames only measure
        let ctx = egui::Context::default();
        for _ in 0..3 {
            session_view(&mut app, &ctx, 0.0);
        }
        // the table is folded at first, and its title has the sums
        let seen = session_view(&mut app, &ctx, 0.0);
        let mut names = seen.iter().map(|(s, _)| s.as_str());
        assert!(
            names.any(|s| s == "stats · 3.7k tokens · +$4.13?"),
            "{seen:?}"
        );
        assert!(!seen.iter().any(|(s, _)| s == "total"));
        memory::set(&ctx, "stats 1", true);
        for _ in 0..60 {
            session_view(&mut app, &ctx, 0.0);
        }
        let seen = session_view(&mut app, &ctx, 0.0);
        let text: String = seen.iter().map(|(s, _)| format!("{s}\n")).collect();
        let at = |s: &str| text.find(s).unwrap_or_else(|| panic!("no {s} in {text}"));
        // the skills stand under the models; one that was only read has uses and no numbers
        assert!(at("service") < at("skills") && at("skills") < at("tf-dev-mr\n×2\n"));
        assert!(text.contains("\ntf\n×1\nno skill\n"), "{text}");
        assert!(text.contains("custom\n"));
        assert!(at("no skill") < at("code index\nexplore ×4 · 3s · 12.0k chars\nguide ×1"));
        assert!(at("total") < at("planning") && at("planning") < at("implementation"));
        assert!(text.contains("1.6k") && text.contains("2.0k"));
        // the models stand under each row, the sum over both modes under the total
        let names = "total planning implementation service opus haiku";
        let names: Vec<&str> = names.split(' ').collect();
        let rows: Vec<&str> = text
            .lines()
            .map(str::trim)
            .filter(|l| names.iter().any(|n| l.starts_with(n)))
            .collect();
        let want = [
            "total",
            "haiku-5-5",
            "opus-5-6",
            "planning",
            "opus-5-6",
            "implementation",
            "haiku-5-5",
            "opus-5-6",
            "service",
            "haiku-5-5",
        ];
        assert_eq!(rows, want, "{text}");
        assert!(
            text.contains("+$0.12") && text.contains("+$4.00?"),
            "{text}"
        );
        assert!(at("find the custom skills") > at("log"));
        assert!(at("See the skills") > at("find the custom skills"));
        assert!(at("output (8 chars)") > at("See the skills"));
        assert!(at("list the projects") > at("output (8 chars)"));
        assert!(!text.contains("a skill"), "{text}");
    }

    #[test]
    fn a_plan_starts_in_a_new_session_or_in_the_one_that_has_its_tasks() {
        let json = format!(
            r#"{{"models":{MODELS},"nodes":[{{"id":1,"title":"one","state":"todo","root":"dev/a","attached":1}},
            {{"id":2,"title":"two","state":"todo","root":"dev/a","attached":1}},
            {{"id":3,"title":"three","state":"todo","root":"dev/a"}},{{"id":4,"title":"four","state":"todo","root":"dev/b"}}],
            "history":[{{"id":1,"root":"dev/a","ended":5,"title":"the login","block":"groomed","next":"plan","ends":true,"takes":true,"tasks":[{{"id":1}},{{"id":2}}]}}]}}"#
        );
        let app = app(&json);
        let sent = |ids: &[u64], texts: &[&str]| {
            let _ = take_play();
            let seen = click_all(texts, |ui| drop(app.play_button(ui, ids)));
            let seen: String = seen.into_iter().map(|t| t.0 + "\n").collect();
            (take_play(), seen)
        };
        // the free ones: a new session in each project, and no conversation to go on in
        let (_, seen) = sent(&[3], &["plan"]);
        assert!(seen.contains("plan in a new session with\n") && seen.contains("Big 5\n"));
        assert!(!seen.contains("goes on"), "{seen}");
        let (_, seen) = sent(&[3, 4], &["plan 2 tasks"]);
        assert!(seen.contains("plan in 2 new sessions, one in each project, with\n"));
        // one that a session has: a new session with it, or that one with all that is open there
        let button = "plan";
        let (_, seen) = sent(&[1], &[button]);
        assert!(seen.contains("plan in a new session with\n"), "{seen}");
        let to = |on: bool| Some((vec![1], "m-big".to_string(), on));
        assert_eq!(sent(&[1], &[button, "Big 5"]).0, to(false));
        let on = "goes on in its conversation";
        assert_eq!(sent(&[1], &[button, on, "Big 5"]).0, to(true));
        let (_, seen) = sent(&[1], &[button, on]);
        assert!(
            seen.contains("plan its 2 open tasks in the same session with\n"),
            "{seen}"
        );
        // no one session has both
        let (_, seen) = sent(&[1, 3], &["plan 2 tasks"]);
        assert!(seen.contains("plan in a new session with\n") && !seen.contains("goes on"));
        // the session stands apart from the history, with the same step and its end
        let bar = drawn_text(|ui| {
            let s = &app.input.history[0];
            app.session_block(ui, s, &mut None, &mut None)
        });
        assert!(
            bar.contains("plan 2 tasks\n") && bar.contains("end\n"),
            "{bar}"
        );
    }

    #[test]
    fn picked_tasks_join_a_session_that_is_planned_or_groomed() {
        let page = |block: &str, session: &str| {
            let mut app = app(&format!(
                r#"{{"models":{MODELS},"nodes":[{{"id":1,"title":"one","state":"todo","root":"dev/a","attached":1}},
                {{"id":2,"title":"two","state":"todo","root":"dev/a","groom":true,"regroom":true}},{{"id":3,"title":"three","state":"draft","root":"dev/a","groom":true}},
                {{"id":4,"title":"four","state":"todo","root":"dev/b"}},{{"id":5,"title":"five","state":"done","root":"dev/a","noplay":"done: no"}}],
                "{block}":[{{"id":1,"root":"dev/a","tasks":[{{"id":1}}],{session}}}]}}"#
            ));
            app.multi = BTreeSet::from([2, 3]);
            app
        };
        let sent = |app: &App, texts: &[&str]| {
            let _ = take_plan();
            let all = app.input.all_sessions();
            let s = all.into_iter().next().unwrap();
            let seen = click_all(texts, |ui| {
                app.session_card(ui, s, &mut None);
            });
            let seen: String = seen.into_iter().map(|t| t.0 + "\n").collect();
            (take_plan(), seen)
        };
        let to = |body: &str| vec![(1, "include", body.to_string())];
        const ADD: &str = "add 2 tasks to plan";
        const SURE: &str = "add and plan again";

        // an agent that plans starts again: the owner confirms it
        let mut app = page("sessions", r#""adds":"warn""#);
        let (out, seen) = sent(&app, &[ADD]);
        assert!(out.is_empty() && !seen.contains(ADD), "{seen}");
        assert!(seen.contains("reset its progress"), "{seen}");
        let (out, seen) = sent(&app, &[ADD, "cancel"]);
        assert!(out.is_empty() && seen.contains(ADD), "{seen}");
        assert_eq!(sent(&app, &[ADD, SURE]).0, to("2 3"));
        // the question goes with the picks it is about
        let s = app.input.sessions[0].clone();
        let none = page("sessions", r#""adds":"warn""#);
        let none = App {
            multi: BTreeSet::new(),
            ..none
        };
        let picked = std::cell::Cell::new(true);
        let seen = click_all(&[ADD, "deselect", "select"], |ui| {
            if ui.button("deselect").clicked() {
                picked.set(false);
            }
            if ui.button("select").clicked() {
                picked.set(true);
            }
            let of = if picked.get() { &app } else { &none };
            of.include_ui(ui, &s);
        });
        assert!(seen.iter().any(|t| t.0 == ADD), "{seen:?}");
        // only what can join is sent
        app.multi = BTreeSet::from([1, 2, 4, 5]);
        assert_eq!(sent(&app, &["add to plan", SURE]).0, to("2"));
        let s = &app.input.sessions[0];
        let (new, not) = model::joins(&app.input, s, app.picks());
        assert_eq!(new, [2]);
        let why = [
            "not added: 1  in this session already",
            "not added: 4  a task of another project",
            "not added: 5  done: no",
        ];
        assert_eq!(not, why);
        // none can: the button is there and does nothing
        app.multi = BTreeSet::from([4, 5]);
        let (out, seen) = sent(&app, &["add to plan"]);
        assert!(out.is_empty() && !seen.contains(SURE), "{seen}");
        // its own tasks, and no pick: no button
        for picks in [vec![], vec![1]] {
            app.multi = BTreeSet::from_iter(picks);
            assert!(!sent(&app, &[]).1.contains("add to plan"));
        }

        // a plan that waits is made again at once
        let app = page("sessions", r#""adds":"now""#);
        assert_eq!(sent(&app, &[ADD]).0, to("2 3"));
        // a grooming takes no open task without words
        let app = page("sessions", r#""adds":"groom""#);
        assert_eq!(sent(&app, &["add to grooming"]).0, to("3"));
        // one that implements takes none
        let app = page("sessions", r#""at":1"#);
        assert!(!sent(&app, &[]).1.contains("add "));

        // a saved plan: with the model and the way that are picked for it
        let saved =
            r#""adds":"now","ended":5,"block":"planned","takes":true,"saved":{"changed":[]}"#;
        let app = page("planned", saved);
        assert_eq!(sent(&app, &[ADD]).0, to("2 3\nm-big fresh"));
        let on = "goes on in its conversation";
        assert_eq!(sent(&app, &["Small 5", on, ADD]).0, to("2 3\nm-small on"));
        let queued = format!(r#"{saved},"queued":{{"at":1,"of":1,"model":"Small 5","on":true}}"#);
        let app = page("planned", &queued);
        assert_eq!(sent(&app, &[ADD]).0, to("2 3\nm-small on"));
    }

    #[test]
    fn why_tasks_did_not_join_stands_at_the_button_once_until_they_do() {
        let json = |tasks: &str| {
            format!(
                r#"{{"nodes":[{{"id":1,"title":"one","state":"todo","root":"a"}},{{"id":2,"title":"two","state":"todo","root":"a"}}],
                "sessions":[{{"id":1,"root":"a","adds":"warn","tasks":[{tasks}]}}]}}"#
            )
        };
        let mut app = app(&json(r#"{"id":1}"#));
        app.selected = Some(2);
        app.start_refused = Some((1, "no room".into()));
        app.apply(serde_json::from_str(&json(r#"{"id":1}"#)).unwrap());
        let card = drawn_text(|ui| {
            app.session_card(ui, &app.input.sessions[0], &mut None);
        });
        assert_eq!(card.matches("no room").count(), 1, "{card}");
        app.apply(serde_json::from_str(&json(r#"{"id":1},{"id":2}"#)).unwrap());
        assert_eq!(app.start_refused, None);
    }

    #[test]
    fn the_next_step_of_a_session_is_the_same_in_every_view() {
        let mut one = groomed("ready", "");
        one.selected = Some(1);
        let task = drawn_text(|ui| one.panel(ui));
        assert!(task.contains("accept as is\n"));
        assert!(task.contains("session · clear"), "{task}");
        let s = one.input.sessions[0].clone();
        let view = drawn_text(|ui| one.session_summary_ui(ui, &s));
        assert!(view.contains("groom\n") && view.contains("accept as is\n"));
        let _ = requests();
        click_all(&["accept as is"], |ui| one.session_summary_ui(ui, &s));
        assert_eq!(requests()[0].0, "grooming/1/1/accept");
    }

    const MODELS: &str = r#"[{"model":"m-big","name":"Big 5","good":"most tasks","price":"$4 in, $20 out"},
        {"model":"m-small","name":"Small 5","good":"small ones","price":"$1 in, $2 out"}]"#;

    /// Clicks the texts one after the other in what `draw` draws, on one page. Returns the texts
    /// that stand there then.
    fn click_all(texts: &[&str], mut draw: impl FnMut(&mut egui::Ui)) -> Vec<(String, egui::Rect)> {
        let ctx = egui::Context::default();
        let mut show = |events: Vec<egui::Event>| {
            let size = egui::vec2(600.0, 2000.0);
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| draw(ui));
            out.textures_delta.clear();
            let texts = out.shapes.iter().filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => {
                    Some((t.galley.text().to_string(), t.visual_bounding_rect()))
                }
                _ => None,
            });
            texts.collect::<Vec<_>>()
        };
        for text in texts {
            show(Vec::new());
            let drawn = show(Vec::new());
            let at = drawn.iter().find(|(t, _)| t == text);
            let pos = at.unwrap_or_else(|| panic!("no `{text}` in {drawn:?}"));
            let pos = pos.1.center();
            show(vec![egui::Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                show(vec![egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::default(),
                }]);
            }
        }
        show(Vec::new())
    }

    #[test]
    fn a_play_starts_with_the_model_the_owner_clicks() {
        let mut app = app(TWO);
        app.input.models = serde_json::from_str(MODELS).unwrap();
        app.input.nodes[0].root = "dev/a".into();
        let sent = |texts: &[&str]| {
            let _ = take_play();
            click_all(texts, |ui| {
                app.play_button(ui, &[1]);
            });
            take_play()
        };
        // the button only opens the list: nothing starts before a model is clicked
        assert_eq!(sent(&["plan"]), None);
        let to = |model: &str| Some((vec![1], model.to_string(), false));
        assert_eq!(sent(&["plan", "Big 5"]), to("m-big"));
        assert_eq!(sent(&["plan", "Small 5"]), to("m-small"));
    }

    #[test]
    fn a_recommendation_marks_a_model_and_selects_none() {
        let mut app = app(TWO);
        app.input.models = serde_json::from_str(MODELS).unwrap();
        app.input.nodes[0].root = "dev/a".into();
        // the list asks for a look when it is opened, and only then
        let _ = take_groom();
        click_all(&["plan"], |ui| {
            app.play_button(ui, &[1]);
        });
        assert_eq!((take_groom(), take_groom()), (Some(vec![1]), None));
        let list = |app: &App| {
            let ids = vec![1];
            let play = model::Play {
                ids,
                ..Default::default()
            };
            drawn_text(|ui| drop(app.play_list_ui(ui, &play)))
        };
        let look = |json: &str| serde_json::from_str(json).unwrap();
        assert!(!list(&app).contains("looking"));
        app.input.grooms = look(r#"[{"ids":[1],"looks":true},{"ids":[1,2],"failed":"other"}]"#);
        let text = list(&app);
        assert!(text.contains("looking at the task...") && !text.contains("other"));
        app.input.grooms = look(r#"[{"ids":[1],"failed":"no answer in 120 s"}]"#);
        assert!(list(&app).contains("no recommendation: no answer in 120 s"));
        app.input.grooms = look(
            r#"[{"ids":[1],"advice":{"model":"m-small","size":"small","why":"one place"},"guess":["tags ui"]}]"#,
        );
        let text = list(&app);
        let at = |s: &str| text.find(s).unwrap_or_else(|| panic!("no {s} in {text}"));
        assert!(at("Big 5") < at("Small 5") && at("Small 5") < at("recommended\n"));
        assert!(at("recommended\n") < at("small · one place"));
        assert_eq!(text.matches("recommended").count(), 1);
        assert!(at("small · one place") < at("a first guess: tags ui"));
        // for the implementation too, where it selects none, of a terminal too
        let json = r#"{"id":1,"mode":"plan ready","approve":true,"tasks":[{"id":1}],
            "advice":{"model":"m-small","size":"small","why":"the plan is complete"}}"#;
        let s: model::Session = serde_json::from_str(json).unwrap();
        let text = drawn_text(|ui| app.approve_ui(ui, &s, "card"));
        assert!(text.contains("this terminal") && text.contains("small · the plan is complete"));
        let _ = take_plan();
        click_all(&["▶ start implementation"], |ui| {
            app.approve_ui(ui, &s, "card")
        });
        assert_eq!(take_plan(), [(1, "start", String::new())]);
    }

    #[test]
    fn the_card_of_a_session_in_a_terminal_names_the_model_that_works() {
        let card = |more: &str| {
            let json = format!(r#"{{"id":1,"model":"Big 5","tasks":[]{more}}}"#);
            let s: model::Session = serde_json::from_str(&json).unwrap();
            drawn_text(|ui| App::model_ui(ui, &s))
        };
        assert_eq!(card(r#","mode":"planning""#), "Big 5\n");
        // an agent of the ui names its own
        let agent = r#","agent":{"name":"claude","state":"planning"}"#;
        assert_eq!(card(agent), "");
    }

    #[test]
    fn a_plan_starts_with_a_model_and_a_terminal_goes_on_with_its_own_first() {
        let mut app = app(TWO);
        app.input.models = serde_json::from_str(MODELS).unwrap();
        let said = |texts: &[&str], more: &str| {
            let json = format!(
                r#"{{"id":1,"mode":"plan ready","approve":true,"tasks":[{{"id":1}}]{more}}}"#
            );
            let s: model::Session = serde_json::from_str(&json).unwrap();
            let _ = take_plan();
            click_all(texts, |ui| app.approve_ui(ui, &s, "card"));
            take_plan()
        };
        let start = "▶ start implementation";
        let is = |model: &str| vec![(1, "start", model.to_string())];
        assert_eq!(said(&[start], ""), is(""));
        assert_eq!(said(&["Small 5", start], ""), is("m-small"));
        assert_eq!(said(&["Small 5", "this terminal", start], ""), is(""));
        let agent = r#","agent":{"name":"claude","state":"plan ready","model":"Small 5"}"#;
        assert_eq!(said(&[start], agent), is("m-big fresh"));
        assert_eq!(said(&["Small 5", start], agent), is("m-small on"));
        // the agent of the ui may leave its place to a fresh one, and its conversation to another model
        let how = is("m-small fresh");
        assert_eq!(said(&["Small 5", "fresh", start], agent), how);
        let goes = "goes on in its conversation";
        assert_eq!(said(&["Big 5", goes, start], agent), is("m-big on"));
        // a saved one: a fresh agent with the model; a refusal is said
        let json = r#"{"id":1,"root":"dev/a","ended":5,"block":"planned","refused":"another one runs","saved":{"changed":[]},"tasks":[{"id":1}]}"#;
        let s: model::Session = serde_json::from_str(json).unwrap();
        let _ = take_plan();
        click_all(&["Small 5", start], |ui| app.saved_ui(ui, &s, "card"));
        assert_eq!(take_plan(), [(1, "implement", "m-small fresh".to_string())]);
        let text = drawn_text(|ui| app.saved_ui(ui, &s, "card"));
        assert!(text.contains("another one runs") && !text.contains("this terminal"));
    }

    /// Where each of the texts stands in what `draw` draws, on a page of its own.
    fn stands(texts: &[&str], draw: impl FnMut(&mut egui::Ui)) -> Vec<egui::Rect> {
        let drawn = click_all(&[], draw);
        let of = |text: &&str| {
            let at = drawn.iter().find(|(t, _)| t == text);
            at.unwrap_or_else(|| panic!("no `{text}` in {drawn:?}")).1
        };
        texts.iter().map(of).collect()
    }

    #[test]
    fn what_comes_by_itself_moves_no_button_of_a_session() {
        let mut app = app(TWO);
        app.input.models = serde_json::from_str(MODELS).unwrap();
        let session = |json: &str, more: &str| -> model::Session {
            serde_json::from_str(&format!(r#"{{"id":1,"tasks":[{{"id":1}}]{json}{more}}}"#))
                .unwrap()
        };
        let advice = r#","advice":{"model":"m-small","size":"small","why":"a long reason that would need several lines of the bar, one after the other, before it has said all there is to say"}"#;
        let approve = r#","approve":true,"mode":"plan ready","agent":{"name":"claude","state":"plan ready","model":"Big 5"}"#;
        let saved =
            r#","root":"dev/a","ended":5,"block":"planned","takes":true,"saved":{"changed":[]}"#;
        let more = [
            r#","looks":true"#,
            advice,
            r#","held":"a session implements in this repository""#,
            r#","refused":"another one runs""#,
            r#","commits":["abc1234"],"claude":"0123456789","resume":"x","stats":[[["opus-5-6",60,1,2,3,4,0]],[]]"#,
        ];
        let start = "▶ start implementation";
        for (json, texts) in [
            (
                approve,
                &[
                    start,
                    "queue",
                    "save as plan",
                    "keep planning",
                    "Small 5",
                    "fresh",
                ][..],
            ),
            (
                saved,
                &[start, "queue", "plan again", "discard", "Small 5", "fresh"][..],
            ),
        ] {
            let at = |more: &str| {
                let s = session(json, more);
                stands(texts, |ui| app.session_card(ui, &s, &mut None))
            };
            let before = at("");
            for more in more {
                assert_eq!(at(more), before, "{more}");
            }
        }
    }

    #[test]
    fn a_list_of_models_opens_over_the_page_and_an_advice_moves_none_of_it() {
        let mut app = app(TWO);
        app.input.models = serde_json::from_str(MODELS).unwrap();
        app.input.nodes[0].root = "dev/a".into();
        app.input.nodes[0].groom = true;
        let shown = |app: &App, clicks: &[&str], texts: &[&str]| {
            let drawn = click_all(clicks, |ui| {
                app.play_button(ui, &[1]);
                ui.label("under it");
            });
            let of = |text: &&str| drawn.iter().find(|(t, _)| t == text).map(|t| t.1);
            texts.iter().map(of).collect::<Vec<_>>()
        };
        let closed = shown(&app, &[], &["under it"]);
        assert!(closed[0].is_some());
        for button in ["plan", "groom"] {
            assert_eq!(shown(&app, &[button], &["under it"]), closed, "{button}");
        }
        let models = ["Big 5", "Small 5"];
        let before = shown(&app, &["plan"], &models);
        assert!(before.iter().all(Option::is_some));
        app.input.grooms = serde_json::from_str(
            r#"[{"ids":[1],"advice":{"model":"m-big","size":"small","why":"one place"}}]"#,
        )
        .unwrap();
        assert_eq!(shown(&app, &["plan"], &models), before);
        // the second list closes the first, and a click beside them closes both
        let two = shown(
            &app,
            &["plan", "groom"],
            &["groom with", "plan in a new session with"],
        );
        assert!(two[0].is_some() && two[1].is_none());
        assert_eq!(shown(&app, &["groom", "under it"], &["groom with"]), [None]);
    }

    #[test]
    fn a_note_and_a_pick_move_nothing_in_the_right_bar() {
        let texts = ["new task", "search", "backlog", "apply"];
        let at = |state: &str, note: &str, account: &str, text: &str| {
            let mut app = app(FOUR);
            app.input.version = serde_json::from_str(&format!(
                r#"{{"now":"0.3.0","state":"{state}","note":"{note}"}}"#
            ))
            .unwrap();
            app.input.account = serde_json::from_str(&format!(
                r#"{{"state":"in","email":"a@b.c","plan":"max","note":"{account}"}}"#
            ))
            .unwrap();
            let button = match text {
                "" => "apply".to_string(),
                text => {
                    app.filters.text.sel.insert(text.to_string());
                    found_text(app.filtered().len())
                }
            };
            let texts = texts.map(|t| if t == "apply" { &button } else { t });
            // a button is as wide as its text: where it begins is what counts
            let all = stands(&texts, |ui| app.panel(ui));
            all.iter().map(|r| r.left_top()).collect::<Vec<_>>()
        };
        let before = at("rest", "", "", "");
        let long = "a reason that is long enough to need more than the one line there is for it in a bar as narrow as this one is";
        assert_eq!(at("failed", long, "", ""), before);
        assert_eq!(at("rest", "", long, ""), before);
        assert_eq!(at("rest", "", "", "a"), before);
    }

    #[test]
    fn a_saved_plan_starts_with_a_fresh_agent_or_goes_on_in_its_conversation() {
        let mut app = app(TWO);
        let plan = |more: &str| -> model::Session {
            let json = format!(
                r#"{{"id":1,"root":"dev/a","ended":5,"block":"planned","saved":{{"changed":[]}},"size":142000{more},"tasks":[{{"id":1}}]}}"#
            );
            serde_json::from_str(&json).unwrap()
        };
        let start = "▶ start implementation";
        let said = |s: &model::Session, texts: &[&str]| {
            let _ = take_plan();
            click_all(texts, |ui| app.saved_ui(ui, s, "card"));
            take_plan()
        };
        let is = |how: &str| [(1, "implement", how.to_string())];
        let s = plan(r#","takes":true"#);
        assert_eq!(said(&s, &[start]), is("fresh"));
        let on = "goes on in its conversation (142.0k tokens)";
        assert_eq!(said(&s, &[on, start]), is("on"));
        assert_eq!(said(&s, &[on, "fresh", start]), is("fresh"));
        // a conversation that is gone is not offered
        let bare = plan("");
        assert!(!drawn_text(|ui| app.saved_ui(ui, &bare, "card")).contains("goes on"));
        assert_eq!(said(&bare, &[start]), is("fresh"));
        app.start_refused = Some((1, "its conversation is open".into()));
        assert!(drawn_text(|ui| app.saved_ui(ui, &s, "card")).contains("is open"));
    }

    #[test]
    fn the_owner_goes_on_talking_under_the_log_of_an_ended_session() {
        let mut app = app(TWO);
        let session = |more: &str| -> model::Session {
            let json = format!(r#"{{"id":1,"size":142000{more},"tasks":[{{"id":1}}]}}"#);
            serde_json::from_str(&json).unwrap()
        };
        // one that runs has its agent, and one with no conversation has nobody to talk to
        for none in [r#","talks":true"#, r#","ended":5"#] {
            let s = session(none);
            assert_eq!(drawn_text(|ui| app.talk_ui(ui, &s)), "");
        }
        let s = session(r#","ended":5,"talks":true,"unanswered":"it broke""#);
        let text = drawn_text(|ui| app.talk_ui(ui, &s));
        assert!(text.contains("it broke") && text.contains("send"), "{text}");
        assert!(
            text.contains("reads its conversation again (142.0k tokens)"),
            "{text}"
        );
        let busy = session(r#","ended":5,"answers":true"#);
        let text = drawn_text(|ui| app.talk_ui(ui, &busy));
        assert!(
            text.contains("the agent answers") && !text.contains("send"),
            "{text}"
        );
        let mute = session(r#","ended":5,"mute":"it is not on this machine""#);
        let text = drawn_text(|ui| app.talk_ui(ui, &mute));
        assert!(
            text.contains("cannot go on here: it is not on this machine"),
            "{text}"
        );
        // the words go to the server once, and are there again when it refuses them
        let id = egui::Id::unique(("talk", 1u64));
        let typed = " why so? ";
        let mut first = true;
        let _ = take_plan();
        let left = click_all(&["send"], |ui| {
            if std::mem::take(&mut first) {
                ui.data_mut(|d| d.insert_temp(id, typed.to_string()));
            }
            app.talk_ui(ui, &s);
        });
        assert_eq!(take_plan(), [(1, "talk", "why so?".to_string())]);
        assert!(left.iter().all(|(t, _)| t != "why so?"), "{left:?}");
        app.start_refused = Some((1, "it is open in a terminal".into()));
        let mut first = true;
        let back = click_all(&[], |ui| {
            if std::mem::take(&mut first) {
                ui.data_mut(|d| d.insert_temp(id.with("sent"), "why so?".to_string()));
            }
            app.talk_ui(ui, &s);
        });
        assert!(back.iter().any(|(t, _)| t == "why so?"), "{back:?}");
        assert!(back.iter().any(|(t, _)| t == "it is open in a terminal"));
    }

    #[test]
    fn a_task_of_a_talk_is_planned_in_its_session_unless_the_owner_says_otherwise() {
        let mut app = app(TWO);
        app.input.models = serde_json::from_str(MODELS).unwrap();
        app.input.nodes[0].root = "dev/a".into();
        app.input.nodes[0].attached = Some(1);
        let s = r#"{"id":1,"ended":5,"takes":true,"next":"plan","tasks":[{"id":1}],
            "progress":{"stages":[["done",1,2,0],["done",1,2,0],["done",1,2,0],["done",1,2,0]],"steps":[]}}"#;
        app.input.history = vec![serde_json::from_str(s).unwrap()];
        let on = |app: &App| {
            let _ = take_play();
            click_all(&["plan", "Big 5"], |ui| {
                app.play_button(ui, &[1]);
            });
            take_play().unwrap().2
        };
        assert!(on(&app));
        app.input.nodes[0].progress = vec![Default::default()];
        assert!(!on(&app));
    }

    #[test]
    fn a_plan_is_queued_and_leaves_the_queue() {
        let mut app = app(TWO);
        app.input.models = serde_json::from_str(MODELS).unwrap();
        let session = |more: &str| -> model::Session {
            let json = format!(
                r#"{{"id":1,"ended":5,"block":"planned","saved":{{"changed":[]}}{more},"tasks":[{{"id":1}}]}}"#
            );
            serde_json::from_str(&json).unwrap()
        };
        let said = |s: &model::Session, texts: &[&str]| {
            let _ = take_plan();
            click_all(texts, |ui| app.next_ui(ui, s, "card", None));
            take_plan()
        };
        let drawn = |s: &model::Session| drawn_text(|ui| app.next_ui(ui, s, "card", None));
        let s = session("");
        let start = "▶ start implementation";
        assert_eq!(
            said(&s, &["Small 5", "queue"]),
            [(1, "enqueue", "m-small fresh".into())]
        );
        // it says its place, how it starts and what it waits for, and nothing to pick is left
        let q = r#","queued":{"at":2,"of":5,"waits":"waits for the session 7","on":true,"model":"Small 5"}"#;
        let queued = session(q);
        let text = drawn(&queued);
        for part in [
            "queued 2 of 5 · Small 5 · goes on in its conversation",
            "waits for the session 7",
        ] {
            assert!(text.contains(part), "no {part} in {text}");
        }
        assert!(!text.contains("Big 5"), "{text}");
        assert_eq!(
            said(&queued, &["leave the queue"]),
            [(1, "dequeue", String::new())]
        );
        assert_eq!(
            said(&queued, &[start]),
            [(1, "implement", "m-small on".into())]
        );
        // a full queue takes none
        let full = session(r#","full":true"#);
        assert_eq!(said(&full, &["queue"]), []);
        // nor one whose end does not merge
        let unfit = session(r#","unfit":"only a plan whose end merges may be queued: x""#);
        assert_eq!(said(&unfit, &["queue"]), []);
        // the button says the place the plan will get
        let third = session(r#","turn":3"#);
        assert_eq!(
            said(&third, &["Small 5", "queue as #3"]),
            [(1, "enqueue", "m-small fresh".into())]
        );
        // a plan that waits for its approval is queued as well
        let s = r#"{"id":1,"approve":true,"mode":"plan ready","tasks":[{"id":1}],"agent":{"name":"claude","state":"plan ready","model":"Big 5"}}"#;
        let s: model::Session = serde_json::from_str(s).unwrap();
        assert_eq!(said(&s, &["queue"]), [(1, "queue", "m-big on".into())]);
        let s = model::Session { turn: 3, ..s };
        assert_eq!(
            said(&s, &["queue as #3"]),
            [(1, "queue", "m-big on".into())]
        );
    }

    #[test]
    fn a_failed_session_is_continued_or_restarted() {
        let app = app(TWO);
        let session = |more: &str| -> model::Session {
            let json = format!(
                r#"{{"id":1,"ended":5,"next":"plan","left":["dev/a: the branch x, 3 files not committed"]{more},"tasks":[{{"id":1}}]}}"#
            );
            serde_json::from_str(&json).unwrap()
        };
        let said = |s: &model::Session, text: &str| {
            let _ = take_plan();
            click_all(&[text], |ui| app.next_ui(ui, s, "card", None));
            take_plan()
        };
        let drawn = |s: &model::Session| drawn_text(|ui| app.next_ui(ui, s, "card", None));
        let planned = r#","takes":true,"block":"planned","saved":{"changed":[]}"#;
        for more in [r#","takes":true"#, planned] {
            let s = session(more);
            assert_eq!(said(&s, "continue"), [(1, "continue", String::new())]);
            assert_eq!(said(&s, "restart"), [(1, "restart", String::new())]);
            let text = drawn(&s);
            assert!(text.contains("left in dev/a: the branch x, 3 files not committed"));
            // these two are the way on: no other start stands beside them
            assert!(!text.contains("start implementation") && !text.contains("goes on in"));
        }
        // a conversation that is open elsewhere does not go on, and a changed plan does not start
        let busy = session(r#","busy":"it runs in a terminal""#);
        assert_eq!(said(&busy, "continue"), []);
        assert_eq!(said(&busy, "restart").len(), 1);
        let old = session(r#","takes":true,"block":"planned","saved":{"changed":[1]}"#);
        assert_eq!(said(&old, "restart"), []);
        assert_eq!(said(&old, "plan again"), [(1, "again", String::new())]);
    }

    #[test]
    fn a_session_has_its_title_over_its_tasks_and_is_found_by_it() {
        let mut app = app(TWO);
        let json = r#"{"id":1,"title":"the login goes back","summary":"It keeps the return url.",
            "tasks":[{"id":1,"status":"working"}]}"#;
        let s: model::Session = serde_json::from_str(json).unwrap();
        app.input.sessions = vec![s.clone()];
        let card = drawn_text(|ui| app.session_card(ui, &s, &mut None));
        let at = |s: &str| card.find(s).unwrap_or_else(|| panic!("no {s} in {card}"));
        assert!(at("the login goes back") < at("It keeps the return url."));
        assert!(at("It keeps the return url.") < at("1  a"));
        // the title is the first row, with the age; the state is the indicator alone
        assert!(card.starts_with("the login goes back\n") && at("ago") < at("It keeps"));
        assert!(!card.contains("session running"));
        // before it has a title its only task names it, or how many it has
        let first = |json: &str| {
            let s: model::Session = serde_json::from_str(json).unwrap();
            drawn_text(|ui| app.session_card(ui, &s, &mut None))
        };
        let untitled = first(r#"{"id":7,"ended":5,"tasks":[{"id":1}]}"#);
        assert!(untitled.starts_with("a\n") && !untitled.contains("session ended"));
        let two = first(r#"{"id":7,"tasks":[{"id":1},{"id":2}]}"#);
        assert!(two.starts_with("2 tasks\n") && two.contains("1  a"));
        let none = first(r#"{"id":7,"tasks":[]}"#);
        assert!(none.starts_with("no task yet\n") && none.contains("what it proposes"));
        // how far it is stands in one row, and an agent of the ui has no word of its own for it
        let way = r#"{"id":1,"tasks":[],"agent":{"name":"claude","state":"implementing"},"progress":{
            "stages":[["done",1,2,3],["done",3,4,0],["now",5,0,0],["todo",0,0,0]],
            "steps":[{"text":"x","tasks":[1],"state":"done"},{"text":"y","tasks":[1],"state":"now"}]}}"#;
        let card = first(way);
        assert!(
            card.contains("claude\ngroom\n─\nplan\n─\nimplement\n1/2\n─\nfinalize\n"),
            "{card}"
        );
        let finds = |q: &str| {
            let texts = Values::texts([q].into_iter(), false);
            model::session_matches(&app.input, &s, &texts)
        };
        assert!(finds("login") && finds("return url") && !finds("logout page"));
    }

    #[test]
    fn the_words_of_a_hook_are_folded_and_a_failure_is_in_the_open() {
        let mut app = app(TWO);
        let json = r#"{"id":1,"hooks":[{"name":"mine","at":5,"text":"the words","failed":"no answer in 120 s"}],
            "tasks":[{"id":1,"status":"working"}]}"#;
        app.input.sessions = vec![serde_json::from_str(json).unwrap()];
        let ctx = egui::Context::default();
        for _ in 0..3 {
            session_view(&mut app, &ctx, 0.0);
        }
        let seen = session_view(&mut app, &ctx, 0.0);
        let text: String = seen.iter().map(|(s, _)| format!("{s}\n")).collect();
        assert!(
            text.contains("hook mine") && !text.contains("the words"),
            "{text}"
        );
        assert!(text.contains("the hook mine failed: no answer in 120 s"));
    }

    #[test]
    fn a_play_that_is_refused_says_why_and_its_session_is_focused_when_it_comes() {
        let mut app = app(TWO);
        app.input.nodes[0].root = "dev/a".into();
        app.selected = Some(1);
        // the list is closed until the button is clicked
        let text = drawn_text(|ui| app.panel(ui));
        assert!(text.contains("\nplan\n") && !text.contains("recommended"));
        // the server refused: the reason is under the button of those tasks, and nothing is focused
        app.played("a session has that task\n");
        assert!(drawn_text(|ui| app.panel(ui)).contains("a session has that task"));
        // it made a session: the view goes to it as soon as the graph has it
        app.played("session 1\ndev/a: started claude\n");
        assert!(!drawn_text(|ui| app.panel(ui)).contains("a session has that task"));
        app.focus_played(1.0);
        assert!(app.focus().is_empty());
        let sent =
            r#"{"id":1,"sent":true,"claude":"aaaaaaaa-1","tasks":[{"id":1,"status":"pending"}]}"#;
        app.input.sessions = vec![serde_json::from_str(sent).unwrap()];
        app.focus_played(2.0);
        assert_eq!((app.session_focus, app.play_session), (Some(1), None));
        assert_eq!(*app.focus(), BTreeSet::from([1]));
    }

    #[test]
    fn the_task_view_starts_with_the_title_and_the_plan_button() {
        let mut app = app(TWO);
        app.input.nodes[0].title = "the title".into();
        app.input.nodes[0].body = "the body".into();
        app.input.nodes[0].priority = Some(model::Priority::High);
        app.selected = Some(1);
        let text = drawn_text(|ui| app.panel(ui));
        assert!(text.contains("1  todo\nhigh\n"), "{text}");
        let at = |s: &str| text.find(s).unwrap_or_else(|| panic!("no {s} in {text}"));
        assert!(at("the title") < at("\nplan\n"));
        assert!(at("\nplan\n") < at("1  todo"));
        assert!(at("1  todo") < at("the body"));
        assert_eq!(text.matches("the title").count(), 1);
        assert!(!text.contains("play"), "{text}");
        // the chips: the types stand in a row after the ones of the status
        assert!(at("status") < at("draft") && at("rip") < at("type"));
        let types = &text[at("type")..];
        assert!(types.find("task") < types.find("bug"), "{types}");
        assert!(at("type") < at("bug") && at("bug") < at("question") && at("question") < at("job"));
    }

    #[test]
    fn how_a_session_ends_is_asked_on_its_card_and_not_in_the_graph() {
        let json = |awaits: &str| {
            format!(
                r#"{{"nodes":[{{"id":1,"title":"a","state":"todo"}}],"edges":[],
                "sessions":[{{"id":1,"tasks":[{{"id":1,"status":"working"}}]}}],
                "plans":[{{"session":1,"proposals":[],"questions":[{{"key":"q1","card":9007199254740001,
                "text":"All done.","header":"End session","awaits":"{awaits}","ends":true,
                "options":[{{"label":"close and commit"}},{{"label":"close only"}}]}}]}}]}}"#
            )
        };
        let card = |awaits: &str| {
            let app = app(&json(awaits));
            assert_eq!(drawn(&app), BTreeSet::from([1]));
            let s = app.input.sessions[0].clone();
            drawn_text(|ui| app.session_block(ui, &s, &mut None, &mut None))
        };
        let page = card("page");
        for part in [
            "choose how it ends",
            "All done.",
            "close and commit",
            "close only",
            "or say what to do",
            "answer in terminal",
        ] {
            assert!(page.contains(part), "no `{part}` in {page}");
        }
        // it is no plan
        assert!(!page.contains("not written yet"), "{page}");
        let terminal = card("terminal");
        assert!(terminal.contains("answer there") && !terminal.contains("close only"));
        // answered: nothing is asked any more
        assert!(!card("").contains("choose how it ends"));
    }

    #[test]
    fn a_plan_is_saved_and_a_saved_one_says_when_it_is_outdated() {
        let node = r#""nodes":[{"id":1,"title":"one","state":"planned"}]"#;
        let running = |tasks: &str| {
            let json = format!(
                r#"{{{node},"sessions":[{{"id":1,"mode":"plan ready","approve":true,"tasks":[{tasks}]}}]}}"#
            );
            let app = app(&json);
            let s = app.input.sessions[0].clone();
            drawn_text(|ui| app.session_block(ui, &s, &mut None, &mut None))
        };
        assert!(running(r#"{"id":1}"#).contains("save as plan"));
        // with no task there is nothing to keep it for
        assert!(!running("").contains("save as plan"));
        let planned = |changed: &str| {
            let json = format!(
                r#"{{{node},"planned":[{{"id":1,"ended":5,"block":"planned","saved":{{"changed":[{changed}]}},"plan":"do","tasks":[{{"id":1}}]}}]}}"#
            );
            let mut app = app(&json);
            assert_eq!(app.visible_sessions().map(|v| v.len()), [0, 1, 0]);
            drawn_text(|ui| app.sessions_ui(ui))
        };
        let fresh = planned("");
        for part in ["planned", "start implementation", "plan again", "discard"] {
            assert!(fresh.contains(part), "no `{part}` in {fresh}");
        }
        assert!(!fresh.contains("outdated"));
        assert!(planned("1").contains("changed since the plan was saved: 1"));
        // a plan that must not run beside another one says what it waits for
        let json = format!(
            r#"{{{node},"planned":[{{"id":1,"ended":5,"block":"planned","saved":{{}},"held":"waits for the session 7","tasks":[]}}]}}"#
        );
        let mut app = app(&json);
        assert!(drawn_text(|ui| app.sessions_ui(ui)).contains("waits for the session 7"));
    }

    #[test]
    fn the_bar_has_the_ended_sessions_by_how_far_they_came_and_no_next_step_in_the_history() {
        let one = |id: u64, ended: u64, more: &str| {
            format!(r#"{{"id":{id},"title":"s{id}","ended":{ended},{more},"tasks":[{{"id":1}}]}}"#)
        };
        let history = [
            one(11, 90, r#""block":"history""#),
            one(12, 80, r#""block":"history","saved":{"changed":[1]}"#),
            one(13, 70, r#""block":"groomed","next":"plan","ends":true"#),
            one(14, 60, r#""block":"stopped","next":"plan","ends":true"#),
            one(15, 50, r#""block":"implemented","ends":true"#),
            one(16, 40, r#""block":"planned","next":"plan","ends":true"#),
        ];
        // the queue stands before them, in its order, although its first plan is the oldest
        let queued = |id: u64, ended: u64, at: u64| {
            let q = format!(
                r#""block":"planned","next":"start","saved":{{}},"queued":{{"at":{at},"of":2}}"#
            );
            one(id, ended, &q)
        };
        let planned = [
            one(17, 30, r#""block":"planned","next":"start","saved":{}"#),
            queued(18, 10, 1),
            queued(19, 20, 2),
        ]
        .join(",");
        let json = format!(
            r#"{{"nodes":[{{"id":1,"title":"one","state":"todo"}}],"planned":[{planned}],"history":[{}]}}"#,
            history.join(",")
        );
        let mut app = app(&json);
        let text = drawn_text(|ui| app.sessions_ui(ui));
        let names =
            "queued s18 s19 implemented s15 planned s16 s17 groomed s13 stopped s14 history s11 s12";
        let lines = text.lines().filter(|l| names.split(' ').any(|n| n == *l));
        assert_eq!(lines.collect::<Vec<_>>().join(" "), names);
        let counts = "queued 2 implemented 1 planned 2 groomed 1 stopped 1 history 2";
        assert_eq!(section_counts(&text), counts);
        let (_, history) = text.split_once("\nhistory\n").unwrap();
        assert!(history.contains("a later session has the tasks of this plan"));
        for step in ["▶", "\nplan\n", "end\n", "plan again", "discard"] {
            assert!(!history.contains(step), "`{step}` in {history}");
        }
    }

    /// The names of the sections in a drawn sessions bar, each with the text right after it.
    fn section_counts(text: &str) -> String {
        let blocks = model::Block::ALL.map(|b| b.name());
        let names = [&["running", "queued"], blocks.as_slice()].concat();
        let lines: Vec<&str> = text.lines().collect();
        let pairs = lines.windows(2).filter(|w| names.contains(&w[0]));
        pairs.map(|w| w.join(" ")).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn a_section_name_counts_the_sessions_the_filters_of_the_bar_leave() {
        let mut app = app(r#"{"nodes":[],
            "sessions":[{"id":1,"title":"alpha","root":"dev/a","tasks":[]},
                {"id":2,"title":"beta","root":"dev/a","tasks":[]},
                {"id":3,"title":"gamma","root":"dev/b","tasks":[]}],
            "history":[{"id":4,"title":"alpha","root":"dev/b","ended":5,"tasks":[]},
                {"id":5,"title":"beta","root":"dev/b","ended":6,"tasks":[]}]}"#);
        let counts = |app: &mut App| section_counts(&drawn_text(|ui| app.sessions_ui(ui)));
        assert_eq!(counts(&mut app), "running 3 history 2");
        app.session_text.query = "alpha".into();
        assert_eq!(counts(&mut app), "running 1 history 1");
        // a section with nothing to show has no name, so no zero
        app.session_projects.sel.insert("dev/a".into());
        assert_eq!(counts(&mut app), "running 1");
    }

    #[test]
    fn the_queued_sessions_stand_by_project_each_queue_in_its_order() {
        let one = |id: u64, root: &str, block: &str, at: u64| {
            format!(
                r#"{{"id":{id},"title":"s{id}","root":"{root}","ended":{id},"block":"{block}","saved":{{}},"queued":{{"at":{at},"of":2}},"tasks":[]}}"#
            )
        };
        let planned = [
            one(21, "dev/b", "planned", 1),
            one(22, "dev/a", "planned", 2),
            one(23, "dev/b", "planned", 2),
            one(24, "dev/a", "planned", 1),
        ]
        .join(",");
        // its tasks went on in a later session, and the queue did not come to it yet
        let gone = one(25, "dev/a", "history", 1);
        let json = format!(
            r#"{{"nodes":[],"sessions":[{{"id":20,"title":"s20","tasks":[]}}],"planned":[{planned}],"history":[{gone}]}}"#
        );
        let mut app = app(&json);
        let shown = |app: &mut App| {
            let text = drawn_text(|ui| app.sessions_ui(ui));
            let word = |l: &&str| {
                let title = l
                    .strip_prefix('s')
                    .is_some_and(|n| n.parse::<u64>().is_ok());
                title || ["running", "queued", "planned", "history", "dev/a", "dev/b"].contains(l)
            };
            text.lines().filter(word).collect::<Vec<_>>().join(" ")
        };
        // a card names its project under its title
        assert_eq!(
            shown(&mut app),
            "running s20 queued dev/a s24 dev/a s22 dev/a dev/b s21 dev/b s23 dev/b history s25 dev/a"
        );
        // with no plan in a queue there is no section
        app.input.planned.clear();
        assert_eq!(shown(&mut app), "running s20 history s25 dev/a");
    }

    #[test]
    fn a_queued_session_is_dragged_to_another_place_of_its_queue() {
        // presses the card `from`, moves to the card `to`, `part` of its height down, and lets it go
        fn drag(from: &str, to: &str, part: f32, esc: bool) -> (App, usize, Vec<(u64, String)>) {
            let one = |id: u64, root: &str, more: &str| {
                format!(
                    r#"{{"id":{id},"title":"s{id}","root":"{root}","ended":{id},"block":"planned","saved":{{}},"tasks":[]{more}}}"#
                )
            };
            let at = |at: u64| format!(r#","queued":{{"at":{at},"of":3}}"#);
            let planned = [
                one(1, "dev/a", &at(1)),
                one(2, "dev/a", &at(2)),
                one(3, "dev/a", &at(3)),
                one(4, "dev/b", &at(1)),
                one(5, "dev/a", ""),
            ];
            let mut app = app(&format!(
                r#"{{"nodes":[],"planned":[{}]}}"#,
                planned.join(",")
            ));
            let ctx = egui::Context::default();
            let mut frame = |events: Vec<egui::Event>| {
                let size = egui::vec2(600.0, 2000.0);
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                    events,
                    ..Default::default()
                };
                let mut out = ctx.run_ui(input, |ui| app.sessions_ui(ui));
                out.textures_delta.clear();
                let (mut cards, mut texts, mut lines) = (Vec::new(), Vec::new(), 0);
                for s in &out.shapes {
                    match &s.shape {
                        // the frame of a card, not a button of it
                        egui::Shape::Rect(r) if r.rect.height() > 60.0 => cards.push(r.rect),
                        egui::Shape::Text(t) => {
                            texts.push((t.galley.text().to_string(), t.visual_bounding_rect()))
                        }
                        egui::Shape::LineSegment { stroke, .. } if stroke.width == 3.0 => {
                            lines += 1
                        }
                        _ => {}
                    }
                }
                (cards, texts, lines)
            };
            let _ = take_plan();
            frame(Vec::new());
            let (cards, texts, _) = frame(Vec::new());
            let title = |name: &str| texts.iter().find(|(t, _)| t == name).unwrap().1;
            let card = |name: &str| {
                let of = cards.iter().find(|c| c.contains_rect(title(name)));
                *of.unwrap_or_else(|| panic!("no card of {name}"))
            };
            let start = title(from).center();
            let rect = card(to);
            let end = egui::pos2(start.x, rect.top() + rect.height() * part);
            let button = |pos, pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::default(),
            };
            frame(vec![egui::Event::PointerMoved(start)]);
            frame(vec![button(start, true)]);
            if from != to {
                frame(vec![egui::Event::PointerMoved(start.lerp(end, 0.5))]);
                frame(vec![egui::Event::PointerMoved(end)]);
            }
            if esc {
                frame(vec![egui::Event::Key {
                    key: egui::Key::Escape,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::default(),
                }]);
            }
            let (_, _, lines) = frame(Vec::new());
            frame(vec![button(if from == to { start } else { end }, false)]);
            frame(Vec::new());
            let said = take_plan().into_iter().map(|(id, what, body)| {
                assert_eq!(what, "move");
                (id, body)
            });
            let said = said.collect();
            (app, lines, said)
        }
        for (from, to, part, is) in [
            ("s3", "s1", 0.2, Some((3, "before 1"))),
            ("s3", "s1", 0.8, Some((3, "after 1"))),
            ("s1", "s3", 0.8, Some((1, "after 3"))),
            ("s1", "s3", 0.2, Some((1, "before 3"))),
            // where it stands already
            ("s1", "s2", 0.2, None),
            ("s2", "s1", 0.8, None),
            // another project, and a plan in no queue, as the place and as what is dragged
            ("s1", "s4", 0.2, None),
            ("s1", "s5", 0.2, None),
            ("s5", "s1", 0.2, None),
        ] {
            let (app, lines, said) = drag(from, to, part, false);
            let is: Vec<_> = is.into_iter().map(|(id, b)| (id, b.to_string())).collect();
            assert_eq!(said, is, "{from} to {part} of {to}");
            assert_eq!(lines, is.len(), "{from} to {part} of {to}");
            assert!(app.focused_session().is_none());
        }
        let (_, lines, said) = drag("s3", "s1", 0.2, true);
        assert!(lines == 0 && said.is_empty());
        // a click without a drag focuses it as before
        let (app, _, said) = drag("s2", "s2", 0.5, false);
        assert!(said.is_empty());
        assert_eq!(app.shown_session().map(|s| s.id), Some(2));
    }

    #[test]
    fn a_click_on_a_session_of_a_stage_focuses_it_also_in_the_history() {
        let json = r#"{"nodes":[{"id":1,"title":"one","state":"todo","attached":8,
            "progress":[["done",[[7,50,60],[1,10,20]]],["waits",[[8,30,40]]],["todo",[]],["todo",[]]]}],
            "history":[{"id":1,"title":"first look","ended":20,"tasks":[{"id":1}]},
            {"id":7,"title":"second look","ended":60,"tasks":[{"id":1}]},
            {"id":8,"title":"the plan","ended":40,"block":"planned","tasks":[{"id":1}]}]}"#;
        let mut app = app(json);
        app.selected = Some(1);
        let text = drawn_text(|ui| app.panel(ui));
        let at = |t: &str| text.find(t).unwrap_or_else(|| panic!("no `{t}` in {text}"));
        assert!(at("groom") < at("second look") && at("second look") < at("first look"));
        assert!(at("first look") < at("the plan"));
        // the stage names the session already
        assert!(!text.contains("session · "), "{text}");
        click_all(&["first look"], |ui| app.panel(ui));
        assert_eq!(app.focused_session().map(|s| s.id), Some(1));
    }

    #[test]
    fn the_details_bar_opens_at_a_third_of_the_page_and_keeps_its_width() {
        // the width of the bar on a page `page` wide, beside the bar of the sessions
        let frame = |ctx: &egui::Context, page: f32, open: &mut bool, events: Vec<egui::Event>| {
            let size = egui::vec2(page, 600.0);
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                events,
                ..Default::default()
            };
            let mut width = 0.0;
            let mut out = ctx.run_ui(input, |ui| {
                App::sessions_bar(ui, &mut true, |ui| ui.take_available_space());
                let before = ui.available_width();
                App::details_bar(ui, open, |ui| ui.take_available_space());
                width = before - ui.available_width();
            });
            out.textures_delta.clear();
            width
        };
        for page in [1200.0, 1800.0] {
            let ctx = egui::Context::default();
            // the bar slides for a moment when it opens or hides
            let width = |mut open| {
                let widths = (0..60).map(|_| frame(&ctx, page, &mut open, Vec::new()));
                widths.last().unwrap()
            };
            assert!((width(true) - page / 3.0).abs() < 1.0);
            // dragged 100 to the left, then hidden and shown: the width of the owner stays
            let at = |x: f32| egui::pos2(x, 300.0);
            let edge = page - page / 3.0;
            let button = |x, pressed| egui::Event::PointerButton {
                pos: at(x),
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            let to = |x| egui::Event::PointerMoved(at(x));
            for events in [
                vec![to(edge)],
                vec![button(edge, true)],
                vec![to(edge - 50.0)],
                vec![to(edge - 100.0)],
                vec![button(edge - 100.0, false)],
            ] {
                frame(&ctx, page, &mut true, events);
            }
            let dragged = width(true);
            assert!((dragged - page / 3.0 - 100.0).abs() < 2.0, "{dragged}");
            assert_eq!(width(false), 0.0);
            assert_eq!(width(true), dragged);
            // dragged under its least width it hides, and it comes back as wide as it was before
            let mut open = true;
            let edge = page - dragged;
            for events in [
                vec![to(edge)],
                vec![button(edge, true)],
                vec![to(page - DETAILS_MIN - 5.0)],
            ] {
                frame(&ctx, page, &mut open, events);
            }
            assert!(open, "the least width is one it may have");
            frame(&ctx, page, &mut open, vec![to(page - DETAILS_MIN + 40.0)]);
            frame(&ctx, page, &mut open, vec![]);
            assert!(!open);
            let end = vec![button(page - DETAILS_MIN + 40.0, false)];
            frame(&ctx, page, &mut open, end);
            assert_eq!((open, width(false)), (false, 0.0));
            assert_eq!(width(true), dragged);
        }
    }

    #[test]
    fn a_hidden_bar_has_a_chevron_that_opens_it_and_an_open_one_has_none() {
        let ctx = egui::Context::default();
        let mut app = filtered_page(&ctx);
        // the bottom corners of the graph, which is the whole page while both bars are hidden
        let corners = [egui::pos2(40.0, 860.0), egui::pos2(1560.0, 860.0)];
        let there = |ctx: &egui::Context, at| {
            let layer = ctx.layer_id_at(at);
            layer.is_some_and(|l| l.order == egui::Order::Foreground)
        };
        for view in [View::Tasks, View::Tags] {
            app.set_view(view);
            (app.left_open, app.right_open) = (false, false);
            (0..60).for_each(|_| frame(&mut app, &ctx, vec![]));
            assert_eq!(corners.map(|at| there(&ctx, at)), [true, true]);
            click_at(&mut app, &ctx, corners[0]);
            assert_eq!((app.left_open, app.right_open), (true, false));
            click_at(&mut app, &ctx, corners[1]);
            assert_eq!((app.left_open, app.right_open), (true, true));
            (0..60).for_each(|_| frame(&mut app, &ctx, vec![]));
            assert_eq!(corners.map(|at| there(&ctx, at)), [false, false]);
        }
    }

    /// The widths of the bar of the sessions and of the details after each of 60 frames.
    fn bar_widths(
        mut left: impl FnMut(&mut egui::Ui),
        mut right: impl FnMut(&mut egui::Ui),
    ) -> Vec<(f32, f32)> {
        let ctx = egui::Context::default();
        let size = egui::vec2(1500.0, 900.0);
        let mut widths = Vec::new();
        for _ in 0..60 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                let page = ui.available_width();
                App::sessions_bar(ui, &mut true, &mut left);
                let rest = ui.available_width();
                App::details_bar(ui, &mut true, &mut right);
                widths.push((page - rest, rest - ui.available_width()));
            });
            out.textures_delta.clear();
        }
        widths
    }

    #[test]
    fn no_switch_and_no_wide_content_widens_a_bar() {
        let app = std::cell::RefCell::new(planning());
        {
            let mut app = app.borrow_mut();
            let app = &mut *app;
            for pick in [
                &mut app.filters.text,
                &mut app.filters.tags,
                &mut app.filters.projects,
                &mut app.session_text,
                &mut app.session_projects,
                &mut app.session_tags,
            ] {
                pick.all = true;
            }
        }
        let widths = bar_widths(
            |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| app.borrow_mut().sessions_ui(ui));
            },
            |ui| app.borrow_mut().panel(ui),
        );
        assert_eq!(widths[1], widths[59], "with every switch at `and`");
        let wide = |ui: &mut egui::Ui| {
            ui.allocate_space(egui::vec2(ui.available_width() + 5.0, 20.0));
        };
        let widths = bar_widths(wide, wide);
        assert_eq!(widths[1], widths[59], "with content wider than the bar");
    }

    #[test]
    fn the_input_of_a_search_fits_its_bar_in_every_mode_with_either_switch() {
        for by in [By::Text, By::Projects, By::Tags] {
            for all in [false, true] {
                drawn_text(|ui| {
                    let mut pick = Pick {
                        all,
                        ..Default::default()
                    };
                    let o = Overlay {
                        of: Of::Tasks,
                        by,
                        at: None,
                        fresh: false,
                    };
                    let room = ui.max_rect().width();
                    let id = egui::Id::unique("row");
                    let row = ui.scope(|ui| input_ui(ui, &mut pick, o, id));
                    let has = row.response.rect.width();
                    assert!(has <= room, "{by:?} {all}: {has} in {room}");
                });
            }
        }
    }

    #[test]
    fn the_log_is_shown_for_its_session_only() {
        let mut app = planning();
        let entry = |pos, kind, head: &str, text: &str| model::LogEntry {
            pos,
            at: 50_700,
            kind,
            head: head.into(),
            text: text.into(),
            tf: None,
        };
        let log = vec![
            entry(1, model::Said::Owner, "", "do it"),
            entry(2, model::Said::Answer, "Which?", "this one"),
            entry(3, model::Said::Plan, "approved", "# steps"),
            entry(4, model::Said::Agent, "", "it is done"),
        ];
        app.log = Some((1, log));
        let text = drawn_text(|ui| app.log_ui(ui, 1));
        for part in [
            "you",
            "14:05",
            "do it",
            "Which?",
            "this one",
            "plan approved",
            "it is done",
        ] {
            assert!(text.contains(part), "no `{part}` in {text}");
        }
        assert!(!text.contains("steps"), "a plan is folded: {text}");
        assert_eq!(drawn_text(|ui| app.log_ui(ui, 2)), "");
    }

    /// A frame of the view of the first session on a page 500 wide and 800 high, with the pointer in
    /// its middle: the texts that are on the screen, each with its place.
    fn session_view(app: &mut App, ctx: &egui::Context, wheel: f32) -> Vec<(String, egui::Rect)> {
        let wheel = egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, wheel),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: egui::Modifiers::NONE,
        };
        session_frame(app, ctx, egui::pos2(250.0, 400.0), wheel)
    }

    /// `session_view` with the pointer at `at` and the event `then`.
    fn session_frame(
        app: &mut App,
        ctx: &egui::Context,
        at: egui::Pos2,
        then: egui::Event,
    ) -> Vec<(String, egui::Rect)> {
        fn of(s: &egui::Shape, clip: egui::Rect, out: &mut Vec<(String, egui::Rect)>) {
            match s {
                egui::Shape::Text(t) => {
                    let at = t.visual_bounding_rect().intersect(clip);
                    if at.height() > 1.0 {
                        out.push((t.galley.text().to_string(), at));
                    }
                }
                egui::Shape::Vec(v) => v.iter().for_each(|s| of(s, clip, out)),
                _ => {}
            }
        }
        let page = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(500.0, 800.0));
        let input = egui::RawInput {
            screen_rect: Some(page),
            events: vec![egui::Event::PointerMoved(at), then],
            ..Default::default()
        };
        let s = app.input.sessions[0].clone();
        let mut out = ctx.run_ui(input, |ui| app.session_summary_ui(ui, &s));
        out.textures_delta.clear();
        let mut seen = Vec::new();
        for s in &out.shapes {
            of(&s.shape, s.clip_rect.intersect(page), &mut seen);
        }
        seen
    }

    /// A session with a plan longer than the page and a log, whose agent asks how it ends.
    fn long_session(mode: &str) -> App {
        let plan: String = (0..100).map(|i| format!("step {i}\\n\\n")).collect();
        let mut app = app(&format!(
            r#"{{"nodes":[{{"id":1,"title":"a","state":"todo"}}],"edges":[],
            "sessions":[{{"id":1,"mode":"{mode}","plan":"{plan}","tasks":[{{"id":1,"status":"working"}}]}}],
            "plans":[{{"session":1,"proposals":[],"questions":[{{"key":"q1","card":9007199254740001,
            "text":"All done.","header":"End session","awaits":"page","ends":true,
            "options":[{{"label":"close and commit"}},{{"label":"close only"}}]}}]}}]}}"#
        ));
        let entry = |pos| model::LogEntry {
            pos,
            at: 50_700,
            kind: model::Said::Agent,
            head: String::new(),
            text: format!("entry {pos}"),
            tf: None,
        };
        app.log = Some((1, (0..100).map(entry).collect()));
        app
    }

    #[test]
    fn the_log_and_the_end_of_a_session_are_in_reach_under_a_long_plan() {
        for mode in ["implementing", "plan ready"] {
            let mut app = long_session(mode);
            let ctx = egui::Context::default();
            // to the end of the view, and of the log in it
            for _ in 0..200 {
                session_view(&mut app, &ctx, -200.0);
            }
            let seen = session_view(&mut app, &ctx, 0.0);
            let has = |t: &str| seen.iter().any(|(s, _)| s == t);
            assert!(
                has("close and commit") && has("close only"),
                "{mode}: {seen:?}"
            );
            assert!(has("entry 99"), "{mode}: {seen:?}");
            let entries = seen.iter().filter(|(s, _)| s.starts_with("entry "));
            let log = entries.fold(egui::Rect::NOTHING, |all, (_, at)| all.union(*at));
            assert!(
                log.height() > 250.0,
                "{mode}: the log is {} high",
                log.height()
            );
        }
    }

    #[test]
    fn a_dangerous_option_has_a_badge_and_its_whole_label_is_the_answer() {
        let mut app = long_session("implementing");
        let label = "[danger] close, commit and deploy";
        app.input.plans[0].questions[0].options[0].label = label.into();
        let ctx = egui::Context::default();
        let mut seen = Vec::new();
        for _ in 0..3 {
            seen = session_view(&mut app, &ctx, 0.0);
        }
        let button = seen.iter().find(|(s, _)| s.contains("deploy")).unwrap();
        assert_eq!(button.0, " danger close, commit and deploy");
        let at = button.1.center();
        PLAN.with(|p| p.borrow_mut().clear());
        for pressed in [true, false] {
            let size = egui::vec2(400.0, 600.0);
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                events: vec![
                    egui::Event::PointerMoved(at),
                    egui::Event::PointerButton {
                        pos: at,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    },
                ],
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                let s = app.input.sessions[0].clone();
                app.session_summary_ui(ui, &s);
            });
            out.textures_delta.clear();
        }
        let sent = PLAN.with(|p| std::mem::take(&mut *p.borrow_mut()));
        assert_eq!(sent, [(1, "answer", format!("q1 {label}"))]);
    }

    #[test]
    fn a_click_on_the_header_folds_the_log_and_another_one_opens_it_at_its_end() {
        let mut app = long_session("implementing");
        let ctx = egui::Context::default();
        let entries = |seen: &[(String, egui::Rect)]| {
            let of = seen.iter().map(|(s, _)| s.clone());
            of.filter(|s| s.starts_with("entry ")).collect::<Vec<_>>()
        };
        let mut seen = Vec::new();
        for _ in 0..3 {
            seen = session_view(&mut app, &ctx, 0.0);
        }
        assert!(!entries(&seen).is_empty(), "open at first: {seen:?}");
        for open in [false, true] {
            let header = seen.iter().find(|(s, _)| s == "log");
            let at = header.expect("the header stays").1.center();
            for pressed in [true, false] {
                let click = egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                };
                session_frame(&mut app, &ctx, at, click);
            }
            // the header opens and folds in some frames
            for _ in 0..60 {
                seen = session_view(&mut app, &ctx, 0.0);
            }
            assert_eq!(!entries(&seen).is_empty(), open, "{seen:?}");
            // the view of another session has its own
            let mut other = |id: u64| {
                app.input.sessions[0].id = id;
                app.log.as_mut().unwrap().0 = id;
                let mut seen = Vec::new();
                for _ in 0..60 {
                    seen = session_view(&mut app, &ctx, 0.0);
                }
                !entries(&seen).is_empty()
            };
            assert_eq!((other(2), other(1)), (true, open));
        }
        for _ in 0..200 {
            seen = session_view(&mut app, &ctx, -200.0);
        }
        assert!(entries(&seen).contains(&"entry 99".to_string()), "{seen:?}");
    }

    #[test]
    fn the_plan_of_a_session_is_open_until_it_is_approved() {
        let plan = |mode| {
            let mut app = long_session(mode);
            let ctx = egui::Context::default();
            session_view(&mut app, &ctx, 0.0);
            let seen = session_view(&mut app, &ctx, 0.0);
            seen.iter().any(|(s, _)| s.starts_with("step "))
        };
        assert!(plan("plan ready"));
        assert!(!plan("implementing"));
    }

    fn planning() -> App {
        let c = model::TRANSIENT;
        let plan = format!(
            r#""sessions":[{{"id":1,"root":"dev/p","mode":"planning","tasks":[{{"id":1}},{{"id":2}}]}}],
            "plans":[{{"session":1,"proposals":[
                {{"key":"p1","card":{},"title":"first","after":["2"],"tags":["ui"]}},
                {{"key":"p2","card":{},"title":"second","after":["p1"]}},
                {{"key":"p3","card":{},"title":"third","declined":true}}],
              "questions":[{{"key":"q1","card":{},"text":"which\none?","awaits":"page",
                "options":[{{"label":"a"}},{{"label":"b"}}]}}]}}]}}"#,
            c + 2,
            c + 4,
            c + 6,
            c + 3
        );
        app(&FOUR.replace(
            r#""edges":[[1,2],[2,3]]}"#,
            &format!(r#""edges":[[1,2],[2,3]],{plan}"#),
        ))
    }

    #[test]
    fn an_answered_question_can_be_answered_again_while_the_plan_is_made() {
        let mut app = planning();
        let mut q = app.input.plans[0].questions[0].clone();
        (q.answer, q.awaits, q.change) = ("a".into(), model::Awaits::No, true);
        let text = drawn_text(|ui| app.question_ui(ui, 1, &q, 0));
        assert!(
            text.contains("answered: a") && text.contains("change the answer"),
            "{text}"
        );
        assert!(!text.contains("your own answer"), "{text}");
        // opened for the answer it has, it closes when the answer is another one
        let mut opened = |q: &model::PlanQuestion, with: &str| {
            drawn_text(|ui| {
                let id = egui::Id::unique(("plan change", "bar", 1u64, &q.key));
                ui.data_mut(|d| d.insert_temp(id, with.to_string()));
                app.question_ui(ui, 1, q, 0)
            })
        };
        let text = opened(&q, "a");
        assert!(
            text.contains("keep the answer") && text.contains("send"),
            "{text}"
        );
        assert!(!text.contains("terminal"), "{text}");
        assert!(!opened(&q, "b").contains("send"));
        q.changed = true;
        assert!(opened(&q, "b").contains("with its next question or plan"));
        // the plan is approved: the answer stands
        q.change = false;
        assert!(!opened(&q, "a").contains("the answer\n") && !opened(&q, "a").contains("send"));
    }

    #[test]
    fn the_view_of_a_planning_has_its_questions_with_their_options() {
        let mut app = planning();
        let mut q = app.input.plans[0].questions[0].clone();
        q.options[0].label = "the first way".into();
        q.options[1].label = "the second way".into();
        let more = |key: &str, text: &str| model::PlanQuestion {
            key: key.into(),
            text: text.into(),
            ..q.clone()
        };
        let mut done = more("q2", "how far?");
        (done.answer, done.awaits, done.change) = ("half".into(), model::Awaits::No, true);
        done.options[0].label = "not offered any more".into();
        let mut end = more("q3", "how does it end?");
        (end.ends, end.awaits) = (true, model::Awaits::No);
        app.input.plans[0].questions = vec![q, done, end];
        let s = app.input.sessions[0].clone();
        take_plan();
        let drawn = click_text("the second way", |ui| app.session_summary_ui(ui, &s));
        assert_eq!(
            take_plan(),
            [(1, "answer", "q1 the second way".to_string())]
        );
        let has = |text: &str| drawn.iter().any(|(t, _)| t == text);
        assert!(has("the first way") && has("answered: half") && has("change the answer"));
        assert!(!has("not offered any more") && !has("how does it end?"));
        // an ended session asks nothing, and the card of a running one has the links only
        let ended = model::Session {
            ended: Some(5),
            ..s.clone()
        };
        let view = drawn_text(|ui| app.session_summary_ui(ui, &ended));
        assert!(!view.contains("the first way"), "{view}");
        let card = drawn_text(|ui| app.session_block(ui, &s, &mut None, &mut None));
        assert!(card.contains("awaiting answer") && !card.contains("the first way"));
    }

    #[test]
    fn a_reworked_draft_joins_its_tree_at_once_and_leaves_it_with_the_plan() {
        let mut app = app(&FOUR.replace(
            r#""id":4,"title":"d","state":"todo""#,
            r#""id":4,"title":"d","state":"draft""#,
        ));
        keep(&mut app);
        let raw = app.input.clone();
        let before = places(&app);
        let mut next = raw.clone();
        next.sessions = serde_json::from_str(r#"[{"id":4,"tasks":[{"id":4}]}]"#).unwrap();
        next.plans = serde_json::from_str(
            r#"[{"session":4,"drafts":[{"id":4,"title":"clear","after":["1"]}]}]"#,
        )
        .unwrap();
        app.apply(next);
        let at = places(&app);
        // a level after the task that blocks it, beside the other one of that level
        assert_eq!((at[&4].0, at[&1]), (at[&2].0, before[&1]), "{at:?}");
        assert!(at[&4] != at[&2]);
        app.paint();
        assert!(app.input.nodes.iter().any(|t| t.id == 4 && t.reworked));
        assert!(drawn_text(|ui| {
            let mut none = None;
            app.plan_ui(ui, 4, &mut none)
        })
        .contains("draft 4  clear"));
        app.apply(raw);
        assert!(app
            .input
            .nodes
            .iter()
            .all(|t| !t.reworked && t.title != "clear"));
        assert!(!app.input.edges.contains(&(1, 4)));
    }

    /// 1 blocks 2; 3 is a bug that came from 1; 4 is a question that came from 2 and unblocks it.
    const CAME: &str = r#"{"nodes":[{"id":1,"title":"a","state":"done"},{"id":2,"title":"b","state":"todo"},
        {"id":3,"title":"c","state":"todo","type":"bug"},{"id":4,"title":"d","state":"done","type":"question"}],
        "edges":[[1,2],[4,2]],"causes":[[1,3],[2,4]]}"#;

    #[test]
    fn a_cause_stands_left_of_what_came_from_it_and_has_a_wire_of_its_own() {
        let mut app = app(CAME);
        let shown = app.shown();
        app.redraw(&shown, &[1, 2, 3, 4], &[]);
        let at = places(&app);
        assert!(at[&1].0 < at[&3].0 && at[&4].0 < at[&2].0, "{at:?}");
        app.route();
        let wires: BTreeSet<_> = app.wires.iter().map(|w| (w.from, w.to)).collect();
        assert_eq!(wires, BTreeSet::from([(1, 2), (4, 2), (1, 3), (2, 4)]));
        // the two wires of a pair do not lie on each other
        let of = |a, b| {
            let w = app.wires.iter().find(|w| (w.from, w.to) == (a, b));
            w.unwrap().points.clone()
        };
        let (blocks, back) = (of(4, 2), of(2, 4));
        assert!(blocks[0].1 != back[back.len() - 1].1);
        let colors = app.cause_colors();
        assert_eq!(colors.get(&(1, 3)).copied(), model::Kind::Bug.color());
        assert_eq!(colors.get(&(2, 4)).copied(), model::Kind::Question.color());
        assert_eq!(colors.len(), 2);
        // two curves of a pair bow apart
        app.view = View::Areas;
        app.route();
        let wires: BTreeSet<_> = app.wires.iter().map(|w| (w.from, w.to)).collect();
        assert_eq!(wires, BTreeSet::from([(1, 2), (4, 2), (1, 3), (2, 4)]));
        // a link says no type, and the details of a task neither: the row of the filter is the one that does
        let said =
            |id| drawn_text(|ui| drop(app.task_link(ui, None, RichText::new("it"), id, false)));
        assert_eq!((said(3), said(1)), ("it\n".to_string(), "it\n".into()));
        app.selected = Some(3);
        let text = drawn_text(|ui| app.panel(ui));
        assert_eq!(text.matches("\nbug\n").count(), 1, "{text}");
    }

    /// Every colour of a shape.
    fn colors_in(s: &egui::Shape, out: &mut BTreeSet<[u8; 4]>) {
        let mut add = |c: Color32| {
            out.insert(c.to_array());
        };
        let line = |s: &egui::epaint::PathStroke| match s.color {
            egui::epaint::ColorMode::Solid(c) => c,
            _ => panic!("a line of many colours"),
        };
        match s {
            egui::Shape::Vec(all) => all.iter().for_each(|s| colors_in(s, out)),
            egui::Shape::Rect(r) => [r.fill, r.stroke.color].into_iter().for_each(add),
            egui::Shape::Circle(c) => [c.fill, c.stroke.color].into_iter().for_each(add),
            egui::Shape::LineSegment { stroke, .. } => add(stroke.color),
            egui::Shape::Path(p) => [p.fill, line(&p.stroke)].into_iter().for_each(add),
            egui::Shape::Text(t) => {
                for s in &t.galley.job.sections {
                    let own = t.override_text_color.unwrap_or(s.format.color);
                    let own = match own {
                        Color32::PLACEHOLDER => t.fallback_color,
                        own => own,
                    };
                    [own, s.format.background].into_iter().for_each(&mut add);
                }
            }
            egui::Shape::Noop => {}
            other => panic!("a shape the test does not know: {other:?}"),
        }
    }

    #[test]
    fn a_bar_has_a_hue_only_in_its_mark_its_links_and_what_may_do_harm() {
        let states = [
            "draft",
            "todo",
            "done",
            "rip",
            "backlog",
            "inprogress",
            "planning",
            "planned",
        ];
        let kinds = ["task", "bug", "question", "job"];
        let nodes = (1..).zip(states).map(|(id, state)| {
            format!(
                r#"{{"id":{id},"title":"t{id}","state":"{state}","type":"{}","priority":"high",
                "tags":["ui","cli"],"projects":["dev/tf"],
                "progress":[["done",[]],["waits",[]],["now",[]],["todo",[]]]}}"#,
                kinds[id % 4]
            )
        });
        let nodes = nodes.collect::<Vec<_>>().join(",");
        let tasks = (1..=8).map(|id| format!(r#"{{"id":{id},"status":"working"}}"#));
        let tasks = tasks.collect::<Vec<_>>().join(",");
        let json = format!(
            r#"{{"nodes":[{nodes}],"edges":[[1,2],[3,2],[4,2],[2,5],[2,6],[2,7]],"causes":[[8,2]],
            "sessions":[{{"id":1,"root":"dev/tf","tasks":[{tasks}],
              "progress":{{"stages":[["done",1,2,0],["done",2,3,0],["now",3,0,0],["todo",0,0,0]],
              "steps":[{{"text":"one","tasks":[2],"state":"done"}},{{"text":"two","tasks":[],"state":"now"}}]}},
              "agent":{{"name":"agent","state":"planning"}},"approve":true,"mode":"plan ready"}}],
            "history":[{{"id":9,"ended":5,"tasks":[{{"id":3}}]}}],
            "plans":[{{"session":1,"proposals":[{{"key":"p1","card":9007199254740002,"title":"new"}}],
              "questions":[{{"key":"q1","card":9007199254740001,"text":"All done.","header":"End session",
              "awaits":"page","ends":true,"options":[{{"label":"[danger] deploy"}},{{"label":"close"}}]}}]}}]}}"#
        );
        for of in theme::ALL {
            for chips in [false, true] {
                let mut app = app(&json);
                (app.filters.chips.bug, app.filters.chips.todo) = (chips, chips);
                app.selected = (!chips).then_some(2);
                if chips {
                    app.focus_session(1, 0.0);
                    app.hold_focus();
                }
                let mut seen = BTreeSet::new();
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1200.0, 3000.0),
                    )),
                    ..Default::default()
                };
                let ctx = egui::Context::default();
                theme::register(&ctx);
                ctx.set_theme(of);
                let mut kept = [Color32::TRANSPARENT; 5];
                let mut out = ctx.run_ui(input, |ui| {
                    theme::follow(ui, of);
                    let c = colors();
                    kept = [c.logo, c.link, c.link_faded, c.warn, c.fail];
                    App::sessions_bar(ui, &mut true, |ui| app.sessions_ui(ui));
                    App::details_bar(ui, &mut true, |ui| app.panel(ui));
                });
                out.textures_delta.clear();
                for s in &out.shapes {
                    colors_in(&s.shape, &mut seen);
                }
                let kept = kept.map(|c| c.to_array());
                let hues = seen.iter().filter(|[r, g, b, a]| {
                    let c = Color32::from_rgba_premultiplied(*r, *g, *b, *a);
                    theme::hue_of(c) > theme::QUIET_HUE
                });
                let hues: BTreeSet<_> = hues.copied().collect();
                let other: Vec<_> = hues.iter().filter(|c| !kept.contains(c)).collect();
                assert!(other.is_empty(), "{of:?} {chips}: {other:?}");
                for (i, c) in kept.iter().enumerate().filter(|(i, _)| *i != 3) {
                    assert!(hues.contains(c), "{of:?} {chips}: {i} is not drawn");
                }
            }
        }
        // the same chip on the graph keeps its colour
        assert!(!theme::is_quiet());
        let color = theme::tag("ui");
        assert_eq!(theme::chip_look(color), (color, colors().ink));
    }

    #[test]
    fn a_task_of_a_session_card_has_one_mark_and_only_a_dropped_one_is_struck() {
        use model::{State, Status};
        let of = |state, status| {
            let (mark, _, struck) = task_mark(state, status);
            (mark, struck)
        };
        // closed in `tf.md`, reported by the agent, or both: one look
        for (state, status) in [
            (Some(State::Done), Status::Pending),
            (Some(State::Done), Status::Done),
            (Some(State::InProgress), Status::Done),
            (None, Status::Done),
        ] {
            assert_eq!(of(state, status), ("✔ done", false));
        }
        for status in [Status::Pending, Status::Working, Status::Done] {
            assert_eq!(of(Some(State::Rip), status), ("rip", true));
        }
        assert_eq!(of(Some(State::InProgress), Status::Working).0, "▶ working");
        let mut app = app(FOUR);
        app.input.nodes[1].state = State::Rip;
        let json =
            r#"{"id":3,"ended":9,"tasks":[{"id":3,"status":"done"},{"id":2,"status":"done"}]}"#;
        let s: model::Session = serde_json::from_str(json).unwrap();
        let card = drawn_text(|ui| app.session_card(ui, &s, &mut None));
        assert!(card.contains("\ndone\n3  c"), "{card}");
        assert!(card.contains("rip\n2  b"), "{card}");
    }

    #[test]
    fn a_question_of_its_own_cause_is_drawn_in_the_column_before_it() {
        // 1 blocks 2 blocks 3; 4 is a question that came from 3 and unblocks it
        let mut app = app(
            r#"{"nodes":[{"id":1,"title":"a","state":"done"},{"id":2,"title":"b","state":"done"},
            {"id":3,"title":"c","state":"todo"},{"id":4,"title":"d","state":"done","type":"question"}],
            "edges":[[1,2],[2,3],[4,3]],"causes":[[3,4]]}"#,
        );
        let shown = app.shown();
        app.redraw(&shown, &[1, 2, 3, 4], &[]);
        let at = places(&app);
        let step = (app.settings.card_w + app.settings.level_gap) as i32;
        assert_eq!(at[&3].0 - at[&4].0, step, "{at:?}");
        assert_eq!(at[&4].0 - at[&2].0, step, "{at:?}");
    }

    #[test]
    fn a_plan_is_cards_among_the_tasks() {
        let mut app = planning();
        let (p1, p2, q1) = (
            model::TRANSIENT + 2,
            model::TRANSIENT + 4,
            model::TRANSIENT + 3,
        );
        // the declined proposal has none
        assert_eq!(drawn(&app), BTreeSet::from([1, 2, 3, 4, p1, p2, q1]));
        // the question names no task: it is about every task of the session
        for e in [(2, p1), (p1, p2), (q1, 1), (q1, 2)] {
            assert!(app.input.edges.contains(&e), "{e:?}");
        }
        // no earlier task left its case open: it came from the tasks being planned
        assert_eq!(app.input.causes, [(1, q1), (2, q1)]);
        let label = |id| {
            let t = app.input.nodes.iter().find(|t| t.id == id).unwrap();
            model::label(t, 64)
        };
        assert_eq!(label(p1), "p1  · planning\nfirst\nui");
        assert_eq!(label(q1), "q1  · awaiting answer  · question\nwhich one?\n");
        // no play takes one
        assert!(!model::play_does(&app.input, &[p1, q1]).can);
        // it is selected and focused like a task, with its cones
        app.click(p2, false);
        assert_eq!(lit(&app), Some(BTreeSet::from([1, 2, p1, p2, q1])));
        app.focus_on(p1, 1.0);
        assert_eq!(one(&app), Some(p1));
        app.levels.base();
        // the search finds it by its title, never by the digits of its id
        app.filters.text.query = "second".into();
        assert_eq!(app.filtered(), HashSet::from([p2]));
        app.filters.text.query = "4503".into();
        assert!(app.filtered().is_empty());
    }

    #[test]
    fn a_click_on_a_session_card_focuses_its_tasks_and_its_plan() {
        let mut app = planning();
        let c = model::TRANSIENT;
        app.click(4, false);
        // the hover: marked, with the cones lit; the selection stays
        app.session_hover.set(Some(1));
        assert_eq!(app.marked(), BTreeSet::from([1, 2, 4, c + 2, c + 3, c + 4]));
        assert_eq!(app.shown_session().map(|s| s.id), Some(1));
        assert_eq!(app.picks(), BTreeSet::from([4]));
        assert!(app.focus().is_empty());
        app.session_hover.set(None);
        assert_eq!(app.marked(), BTreeSet::from([4]));
        // the click: they are the selection and the focus, and the view flies
        app.focus_session(1, 5.0);
        app.hold_focus();
        let all = BTreeSet::from([1, 2, c + 2, c + 3, c + 4]);
        assert_eq!((app.focus(), app.picks()), (&all, all.clone()));
        assert_eq!(app.flight, Some(Flight::new(5.0)));
        assert_eq!(
            lit(&app),
            Some(BTreeSet::from([1, 2, 3, c + 2, c + 3, c + 4]))
        );
        assert_eq!(app.shown_session().map(|s| s.id), Some(1));
        // the hover of a task has the bar for itself
        app.card_hover = Some(4);
        assert!(app.shown_session().is_none());
        app.card_hover = None;
        // a click on a task takes the bar, and the level stays
        app.click(2, false);
        app.hold_focus();
        assert!(*app.focus() == all && app.shown_session().is_none());
    }

    #[test]
    fn what_is_picked_is_seen_on_the_card_of_the_session_in_focus() {
        // the texts of the bar on a fill in the colour of the text, after a click on `click`
        fn picked(app: &mut App, ctx: &egui::Context, click: Option<&str>) -> Vec<String> {
            let mut frame = |events: Vec<egui::Event>| {
                let size = egui::vec2(700.0, 2000.0);
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                    events,
                    ..Default::default()
                };
                let mut out = ctx.run_ui(input, |ui| {
                    App::sessions_bar(ui, &mut true, |ui| app.sessions_ui(ui));
                });
                out.textures_delta.clear();
                let (mut fills, mut texts) = (Vec::new(), Vec::new());
                for s in &out.shapes {
                    match &s.shape {
                        egui::Shape::Rect(r) if r.fill == colors().text => fills.push(r.rect),
                        egui::Shape::Text(t) => {
                            texts.push((t.galley.text().to_string(), t.visual_bounding_rect()))
                        }
                        _ => {}
                    }
                }
                (fills, texts)
            };
            frame(Vec::new());
            if let Some(click) = click {
                let (_, texts) = frame(Vec::new());
                let pos = texts.iter().find(|(t, _)| t == click).unwrap().1.center();
                frame(vec![egui::Event::PointerMoved(pos)]);
                for pressed in [true, false] {
                    frame(vec![egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::default(),
                    }]);
                }
            }
            let (fills, texts) = frame(Vec::new());
            let on = |r: &egui::Rect| fills.iter().any(|f| f.contains_rect(*r));
            let all = texts.into_iter().filter(|(_, r)| on(r));
            // the button that starts has this fill always
            all.map(|(t, _)| t)
                .filter(|t| !t.starts_with('▶'))
                .collect()
        }
        let mut app = App::blank();
        let more = r#","ended":5,"block":"planned","takes":true,"saved":{"changed":[]}"#;
        let tasks = r#"{"id":3},{"id":4}"#;
        with_session(&mut app, &session_in("planned", 3, tasks, more), 3, false);
        app.input.models = serde_json::from_str(MODELS).unwrap();
        app.focus_session(3, 1.0);
        app.hold_focus();
        assert!(app.focused_session().is_some());
        assert_ne!(colors().text, colors().paper_hot);
        let ctx = egui::Context::default();
        assert_eq!(picked(&mut app, &ctx, None), ["Big 5", "fresh"]);
        let small = picked(&mut app, &ctx, Some("Small 5"));
        assert_eq!(small, ["Small 5", "fresh"]);
    }

    #[test]
    fn the_card_of_the_session_in_focus_has_a_bright_border_and_a_fill() {
        // the frames of the bar that are in focus, and the places of its texts
        fn bar(app: &mut App) -> (usize, Vec<(String, egui::Pos2)>) {
            let size = egui::vec2(400.0, 2000.0);
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                ..Default::default()
            };
            let mut out = egui::Context::default().run_ui(input, |ui| {
                App::sessions_bar(ui, &mut true, |ui| app.sessions_ui(ui));
            });
            out.textures_delta.clear();
            let (mut focused, mut texts) = (0, Vec::new());
            for s in &out.shapes {
                match &s.shape {
                    egui::Shape::Rect(r) if r.stroke.width == 2.0 => {
                        assert_eq!(r.stroke.color, colors().text);
                        assert_eq!(r.fill, colors().paper_hot);
                        focused += 1;
                    }
                    // a plan that waits has a thinner border, and no fill
                    egui::Shape::Rect(r) if r.stroke.width == 1.5 => {
                        assert_eq!(r.fill, Color32::TRANSPARENT)
                    }
                    egui::Shape::Text(t) => texts.push((t.galley.text().to_string(), t.pos)),
                    _ => {}
                }
            }
            (focused, texts)
        }
        let tasks = r#"{"id":3},{"id":4}"#;
        for more in ["", r#","approve":true"#] {
            let mut app = App::blank();
            // an older session of the same conversation has the same tasks
            let lists = format!(
                "{},{}",
                session_in("sessions", 3, tasks, more),
                session_in("history", 3, tasks, r#","ended":5"#)
            );
            with_session(&mut app, &lists, 3, false);
            let (focused, plain) = bar(&mut app);
            assert_eq!(focused, 0);
            app.focus_session(3, 1.0);
            app.hold_focus();
            let (focused, texts) = bar(&mut app);
            assert_eq!(focused, 1, "the one in focus only");
            assert!(std::ptr::eq(
                app.focused_session().unwrap(),
                &app.input.sessions[0]
            ));
            if more.is_empty() {
                assert_eq!(texts, plain, "no text moves");
            }
            // Esc ends the focus and keeps the summary
            app.step_down(1.0);
            app.hold_focus();
            assert!(app.shown_session().is_some());
            assert_eq!(bar(&mut app).0, 0);
            // a click on another task leaves the level
            app.focus_session(3, 2.0);
            app.click(1, false);
            app.hold_focus();
            assert_eq!(bar(&mut app).0, 1);
        }
    }

    #[test]
    fn the_focus_of_a_session_follows_what_its_plan_adds() {
        let mut app = planning();
        app.focus_session(1, 5.0);
        app.flight = None;
        let mut next = serde_json::from_str::<Input>(TWO).unwrap();
        next.sessions = app.input.sessions.clone();
        next.plans = app.input.plans.clone();
        next.plans[0].proposals[2].declined = false;
        app.apply(next);
        app.hold_focus();
        assert!(app.focus().contains(&(model::TRANSIENT + 6)));
        assert_eq!(app.flight, None);
        // the session is gone: so is the focus
        app.apply(serde_json::from_str(TWO).unwrap());
        app.hold_focus();
        assert!(app.session_focus.is_none() && app.focus().len() < 3);
    }

    #[test]
    fn the_view_follows_a_focused_task_whose_card_moves() {
        let mut app = app(FOUR);
        keep(&mut app);
        app.focus_on(1, 5.0);
        app.hold_focus();
        app.follow(5.0);
        app.flight = None;
        app.follow(6.0);
        assert_eq!(app.flight, None, "it stays");
        // a newer tree comes first and pushes the one of 1
        let more = FOUR.replace("}],", r#"},{"id":5,"title":"e","state":"todo"}],"#);
        app.apply(serde_json::from_str(&more).unwrap());
        app.hold_focus();
        app.follow(7.0);
        assert_eq!(app.flight, Some(Flight::new(7.0)), "a new order");
        app.flight = None;
        // the task gets a link: 5 blocks it now
        let linked = more.replace("[[1,2]", "[[5,1],[1,2]");
        app.apply(serde_json::from_str(&linked).unwrap());
        app.hold_focus();
        app.follow(8.0);
        assert_eq!(app.flight, Some(Flight::new(8.0)), "a new link");
        app.flight = None;
        // in the hand of the owner it is only noted where the card is
        let move_to = |app: &mut App, y: f32| {
            let card = app.graph.nodes_iter().find(|(_, n)| n.payload().0 == 1);
            let i = card.unwrap().0;
            let node = app.graph.node_mut(i).unwrap();
            node.set_location(egui::pos2(0.0, y));
        };
        app.grab = Some((1, egui::Vec2::ZERO));
        move_to(&mut app, 900.0);
        app.follow(9.0);
        app.grab = None;
        app.follow(10.0);
        assert_eq!(app.flight, None, "in the hand");
        // a task that is only selected is not followed
        app.step_down(1.0);
        app.hold_focus();
        assert_eq!((app.selected, one(&app)), (Some(1), None));
        move_to(&mut app, 1200.0);
        app.follow(11.0);
        assert_eq!(app.flight, None, "not focused");
        app.focus_on(1, 12.0);
        app.follow(12.0);
        app.flight = None;
        move_to(&mut app, 1500.0);
        app.follow(13.0);
        assert_eq!(app.flight, Some(Flight::new(13.0)), "focused again");
    }

    /// Eight tasks in a chain, a column each, with a link from the first to the last too.
    fn chain() -> App {
        let task = |i: u32| format!(r#"{{"id":{i},"title":"t{i}","state":"todo"}}"#);
        let nodes: Vec<_> = (1..=8).map(task).collect();
        let link = |i: u32| format!("[{i},{}]", i + 1);
        let mut edges: Vec<_> = (1..=7).map(link).collect();
        edges.push("[1,8]".into());
        let mut app = app(&format!(
            r#"{{"nodes":[{}],"edges":[{}]}}"#,
            nodes.join(","),
            edges.join(",")
        ));
        let column = app.settings.card_w + app.settings.level_gap;
        let nodes: Vec<_> = app
            .graph
            .nodes_iter()
            .map(|(i, n)| (i, n.payload().0))
            .collect();
        for (i, id) in nodes {
            let at = egui::pos2(id as f32 * column, 0.0);
            app.graph.node_mut(i).unwrap().set_location(at);
        }
        app
    }

    /// The cards that are whole in `bounds`.
    fn inside(app: &App, bounds: egui::Rect) -> BTreeSet<u64> {
        let cards = app.cards().into_iter();
        let held = cards.filter(|(_, c)| bounds.contains_rect(*c));
        held.map(|(id, _)| id).collect()
    }

    /// The tasks of the layer.
    fn lifted(app: &App) -> BTreeSet<u64> {
        let l = app.lifts.last();
        l.map_or(BTreeSet::new(), |l| l.at.keys().copied().collect())
    }

    /// The places the cards on the top level stand at when they do not move.
    fn ends(app: &App) -> BTreeMap<u64, (f32, f32)> {
        let cards = app.cards().into_iter();
        cards.map(|(id, c)| (id, c.center().into())).collect()
    }

    /// The places of the cards of `graph`.
    fn spots(graph: &TaskGraph) -> BTreeMap<u64, (f32, f32)> {
        let nodes = graph.nodes_iter();
        nodes
            .map(|(_, n)| (n.payload().0, n.location().into()))
            .collect()
    }

    #[test]
    fn a_focus_lifts_every_generation_and_the_view_goes_to_all_of_them() {
        let mut app = chain();
        let ground = spots(&app.graph);
        focus_wide(&mut app, 8, 0.0);
        app.raise(0.0);
        assert_eq!(lifted(&app), BTreeSet::from_iter(1..=8));
        let at = ends(&app);
        let column = app.settings.card_w + app.settings.level_gap;
        assert_eq!(at[&8], ground[&8]);
        assert!((at[&8].0 - at[&7].0 - column).abs() < 0.1);
        let (task, all) = app.flight_bounds().unwrap();
        assert_eq!(inside(&app, task), BTreeSet::from([8]));
        assert_eq!(inside(&app, all), lifted(&app));
        // a focus inside the level unfolds its cones there
        focus_wide(&mut app, 1, 0.0);
        app.raise(0.0);
        assert_eq!(
            (app.lifts.len(), lifted(&app)),
            (2, BTreeSet::from_iter(1..=8))
        );
        app.levels.base();
        focus_wide(&mut app, 1, 0.0);
        app.raise(0.0);
        assert_eq!(lifted(&app), BTreeSet::from_iter(1..=8));
        // the cones only: 4 and 5 are in none of 6, once the chain is cut there
        app.input.edges = vec![(1, 2), (2, 3), (6, 7), (7, 8)];
        app.updates += 1;
        app.levels.base();
        focus_wide(&mut app, 7, 0.0);
        app.raise(3.0);
        assert_eq!(lifted(&app), BTreeSet::from([6, 7, 8]));
        // every task of a session is there, with folded cones
        app.levels.base();
        assert!(app.open_focus(BTreeSet::from([1, 7]), None, 4.0));
        app.raise(4.0);
        assert_eq!(lifted(&app), BTreeSet::from([1, 7]));
        // the areas have the same layer, the tags and a replay have none
        app.view = View::Areas;
        app.raise(5.0);
        assert_eq!(lifted(&app).len(), 2);
        app.view = View::Tags;
        app.raise(6.0);
        assert!(app.lifts.is_empty());
        app.view = View::Tasks;
        app.levels.base();
        app.focus_on(99, 7.0);
        app.raise(7.0);
        assert!(app.lifts.is_empty());
        assert_eq!(app.flight_bounds(), None);
        assert_eq!(spots(&app.graph), ground, "the ground never moves");
    }

    /// What the menu of the task `id` offers under `cones`; a click on the one with `click` in it is made.
    fn cones_menu(app: &mut App, id: u64, click: &str) -> Vec<String> {
        let names = std::cell::RefCell::new(None);
        let texts = click_text(click, |ui| {
            let asked = app.cones_ui(ui, id);
            if asked.is_some() {
                *names.borrow_mut() = asked;
            }
        });
        if let Some((side, unfold)) = names.take() {
            app.fold(&model::half(&app.input, id, side), unfold);
        }
        let texts = texts.into_iter().map(|t| t.0);
        texts.filter(|t| t.contains("cone (")).collect()
    }

    #[test]
    fn the_menu_unfolds_and_folds_each_half_of_the_cones_of_a_task() {
        let mut app = chain();
        app.focus_on(5, 0.0);
        app.raise(0.0);
        assert_eq!(lifted(&app), BTreeSet::from([5]), "a layer opens folded");
        let offers = cones_menu(&mut app, 5, "unfold left cone (4)");
        assert_eq!(offers, ["unfold left cone (4)", "unfold right cone (3)"]);
        app.raise(0.0);
        assert_eq!(lifted(&app), BTreeSet::from([1, 2, 3, 4, 5]));
        // from an unfolded task: the focused one stays
        cones_menu(&mut app, 2, "unfold right cone (3)");
        assert_eq!(app.levels.data().unwrap().len(), 8);
        cones_menu(&mut app, 2, "fold right cone (5)");
        assert_eq!(app.levels.data(), Some(&HashSet::from([1, 2, 5])));
        app.raise(0.0);
        let bridges: Vec<_> = app.lifts[0].wires.iter().filter(|w| w.bridge).collect();
        assert_eq!((bridges.len(), bridges[0].from, bridges[0].to), (1, 2, 5));
        assert!(
            ends(&app)[&2].0 < ends(&app)[&5].0,
            "the blocker is on the left"
        );
    }

    #[test]
    fn a_fold_at_the_base_hides_the_cards_and_keeps_their_places() {
        let ctx = egui::Context::default();
        let mut app = filtered_page(&ctx);
        let (at, kept) = (spots(&app.graph), drawn(&app));
        app.click(4, false);
        cones_menu(&mut app, 6, "fold left cone (5)");
        draw(&mut app, &ctx, 1.0, 1.2);
        assert_eq!(app.cards().len(), 3);
        assert_eq!((app.ground().len(), app.selected), (3, None));
        assert_eq!((spots(&app.graph), drawn(&app)), (at.clone(), kept));
        assert!(app.wires.iter().all(|w| w.from > 5));
        // a search finds them all the same, and a layer shows them
        assert_eq!(app.filtered().len(), app.input.nodes.len());
        app.focus_on(3, 2.0);
        draw(&mut app, &ctx, 2.0, 4.0);
        assert_eq!(lifted(&app), BTreeSet::from([3]));
        press(&mut app, &ctx, 4.1, &[egui::Key::R]);
        draw(&mut app, &ctx, 4.2, 6.0);
        assert!(app.levels.hidden().is_empty() && app.cards().len() == 8);
    }

    #[test]
    fn a_double_click_on_a_bridge_unfolds_what_is_between_and_one_click_leaves_the_layer_open() {
        let ctx = egui::Context::default();
        let mut app = filtered_page(&ctx);
        app.open_focus(BTreeSet::from([2, 6]), None, 1.0);
        draw(&mut app, &ctx, 1.0, 3.0);
        let wire = app.lifts[0].wires.iter().find(|w| w.bridge).unwrap();
        let (a, b) = (wire.points[0], wire.points[1]);
        let (zoom, x, y) = app.layout.of(View::Tasks).frame.unwrap();
        let at = egui::pos2((a.0 + b.0) / 2.0 * zoom + x, (a.1 + b.1) / 2.0 * zoom + y);
        // the first click comes alone, the second makes the double one
        click_at(&mut app, &ctx, at);
        assert_eq!(app.levels.data().map(|d| d.len()), Some(2));
        assert!(!app.unmarked, "it is no click on empty space");
        click_at(&mut app, &ctx, at);
        assert_eq!(app.levels.data().map(|d| d.len()), Some(5));
        draw(&mut app, &ctx, 4.0, 6.0);
        assert_eq!(lifted(&app), BTreeSet::from_iter(2..=6));
        assert!(!app.lifts[0].wires.iter().any(|w| w.bridge));
    }

    #[test]
    fn an_unfolded_task_that_no_filter_lets_through_is_faded() {
        let mut app = app(FOUR);
        app.look = None;
        let cut = Cut {
            chips: model::Chips {
                bug: true,
                ..Default::default()
            },
            ..Default::default()
        };
        assert!(app.open_filter(cut, 0.0));
        assert_eq!(app.levels.data(), Some(&HashSet::from([2])));
        app.fold(&model::half(&app.input, 2, Side::Left), true);
        app.raise(0.0);
        assert_eq!(lifted(&app), BTreeSet::from([1, 2]));
        assert_eq!(lit(&app), Some(BTreeSet::from([2])));
    }

    #[test]
    fn a_layer_leaves_the_kept_layout_as_it_is_and_goes_with_the_focus() {
        let ctx = egui::Context::default();
        let mut app = chain();
        keep(&mut app);
        for _ in 0..3 {
            frame(&mut app, &ctx, Vec::new());
        }
        let kept = |app: &App| BTreeMap::from_iter(app.layout.of(View::Tasks).at.clone());
        let (before, ground) = (kept(&app), spots(&app.graph));
        focus_wide(&mut app, 8, 0.0);
        frame(&mut app, &ctx, Vec::new());
        frame(&mut app, &ctx, Vec::new());
        assert_eq!(lifted(&app).len(), 8);
        assert_eq!(
            (kept(&app), spots(&app.graph)),
            (before.clone(), ground.clone())
        );
        app.click(3, false);
        frame(&mut app, &ctx, Vec::new());
        assert_eq!(app.lifts.len(), 1, "a click leaves the level");
        app.step_down(1.0);
        frame(&mut app, &ctx, Vec::new());
        assert!(app.lifts.is_empty());
        assert_eq!((kept(&app), spots(&app.graph)), (before, ground));
    }

    #[test]
    fn the_cards_rise_move_and_land_and_then_nothing_moves() {
        let ctx = egui::Context::default();
        let mut app = chain();
        app.input.edges = vec![(1, 2), (1, 8)];
        app.updates += 1;
        keep(&mut app);
        for i in 0..3 {
            press(&mut app, &ctx, f64::from(i) * 0.1, &[]);
        }
        let ground = spots(&app.graph);
        let between = |a: (f32, f32), b: (f32, f32), at: (f32, f32)| {
            let (lo, hi) = (a.0.min(b.0), a.0.max(b.0));
            lo < at.0 && at.0 < hi
        };
        let run = |app: &mut App, from: f64, to: f64| {
            for i in 0..=((to - from) / 0.05) as u32 {
                press(app, &ctx, from + f64::from(i) * 0.05, &[]);
            }
        };
        // up: 1 is on the page, so the cards wait for no zoom
        focus_wide(&mut app, 1, 1.0);
        press(&mut app, &ctx, 1.0, &[]);
        assert_eq!(spots(app.front())[&8], ground[&8], "on the ground still");
        press(&mut app, &ctx, 1.25, &[]);
        let half = spots(app.front());
        assert!(between(ground[&8], ends(&app)[&8], half[&8]));
        assert_eq!(app.wires_seen(1.25), 0.0);
        // cut in the middle by Esc: from there they go down, and the ground has the page
        press(&mut app, &ctx, 1.26, &[egui::Key::Escape]);
        press(&mut app, &ctx, 1.27, &[]);
        assert!(app.lifts.is_empty() && app.motion.is_some());
        let air = app.air(1.27);
        assert!(between(
            ground[&8],
            (air[&1].at.x, 0.0),
            (air[&8].at.x, 0.0)
        ));
        assert!(app.shade(1.27) > 0.3 && app.shade(1.27) < 0.7);
        press(&mut app, &ctx, 1.9, &[]);
        assert!(app.motion.is_none() && app.air(1.9).is_empty() && app.ghosts.is_empty());
        assert_eq!(app.shade(1.9), 0.0);
        // from a focus to one outside of it the shade stays, and what is in both moves
        app.input.edges = vec![(1, 2), (1, 3), (5, 3), (5, 6)];
        app.updates += 1;
        focus_wide(&mut app, 1, 3.0);
        run(&mut app, 3.0, 5.0);
        assert!(app.motion.is_none());
        assert_eq!(spots(app.front()), ends(&app));
        assert_eq!(app.wires_seen(5.0), 1.0);
        let first = ends(&app);
        focus_wide(&mut app, 5, 5.0);
        press(&mut app, &ctx, 5.0, &[]);
        assert_eq!((app.shade(5.0), app.lifts.len()), (1.0, 1));
        let start = app.air(5.0);
        assert_eq!((start[&3].at.x, start[&3].height), (first[&3].0, 1.0));
        assert_eq!((start[&6].at.x, start[&6].height), (ground[&6].0, 0.0));
        assert!(
            start.contains_key(&2) && !lifted(&app).contains(&2),
            "2 lands"
        );
        run(&mut app, 5.0, 9.0);
        assert!(app.motion.is_none());
        assert_eq!(spots(app.front()), ends(&app));
        assert_eq!(spots(&app.graph), ground);
        // an update that moves no card starts no motion
        app.updates += 1;
        press(&mut app, &ctx, 9.1, &[]);
        assert!(app.motion.is_none() && app.flight.is_none());
    }

    #[test]
    fn a_change_of_tab_makes_the_layer_from_the_ground_of_that_tab() {
        let ctx = egui::Context::default();
        let mut app = chain();
        keep(&mut app);
        press(&mut app, &ctx, 0.0, &[]);
        app.focus_on(8, 0.0);
        let run = |app: &mut App, from: u32, to: u32| {
            for i in from..to {
                press(app, &ctx, f64::from(i) * 0.05, &[]);
            }
        };
        run(&mut app, 1, 30);
        for (view, from) in [(View::Areas, 30), (View::Tags, 70), (View::Tasks, 110)] {
            app.set_view(view);
            run(&mut app, from, from + 1);
            assert_eq!(!app.lifts.is_empty(), view != View::Tags);
            if view == View::Tags {
                continue;
            }
            let ground = app.ground()[&8];
            assert!((app.cards()[&8].center() - ground).length() < 1.0);
            run(&mut app, from + 1, from + 40);
            assert!(app.motion.is_none() && app.flight.is_none());
            // the view went to it
            let (zoom, x, y) = app.layout.of(view).frame.unwrap();
            let page = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1600.0, 900.0));
            for card in app.cards().values() {
                let at = card.center().to_vec2() * zoom + egui::vec2(x, y);
                assert!(page.contains(at.to_pos2()), "{view:?} {at:?}");
            }
        }
    }

    #[test]
    fn a_layer_has_only_what_is_drawn() {
        let mut app = app(FOUR);
        focus_wide(&mut app, 3, 0.0);
        app.unpick();
        // a preview on the level only fades: 1 is the only todo task of it
        app.filters.chips.todo = true;
        app.filtered_by = app.filters.cut();
        app.grow();
        app.raise(0.0);
        assert_eq!(lifted(&app), BTreeSet::from([1, 2, 3]));
        assert_eq!(lit(&app), Some(BTreeSet::from([1])));
    }

    /// Draws the page every 50 ms, from the time `from` to `to`.
    fn draw(app: &mut App, ctx: &egui::Context, from: f64, to: f64) {
        for i in 0..=((to - from) / 0.05).round() as u32 {
            press(app, ctx, from + f64::from(i) * 0.05, &[]);
        }
    }

    /// `chain`, drawn, with 8 a bug that stands alone in its type.
    fn filtered_page(ctx: &egui::Context) -> App {
        let mut app = chain();
        app.input.nodes.iter_mut().find(|t| t.id == 8).unwrap().kind = model::Kind::Bug;
        keep(&mut app);
        draw(&mut app, ctx, 0.0, 0.2);
        app
    }

    /// The page is drawn whole: every card of the top layer is on the screen.
    fn in_sight(app: &App) -> bool {
        let (zoom, x, y) = app.layout.of(View::Tasks).frame.unwrap();
        let page = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1600.0, 900.0));
        app.cards().values().all(|card| {
            let at = card.center().to_vec2() * zoom + egui::vec2(x, y);
            page.contains(at.to_pos2())
        })
    }

    #[test]
    fn picks_are_a_preview_until_they_are_applied_together() {
        let ctx = egui::Context::default();
        let mut app = filtered_page(&ctx);
        app.filters.chips.todo = true;
        app.filters.chips.bug = true;
        draw(&mut app, &ctx, 1.0, 2.0);
        assert_eq!(lit(&app), Some(BTreeSet::from([8])));
        assert!(app.levels.shown().is_empty() && app.lifts.is_empty() && app.flight.is_none());
        press(&mut app, &ctx, 2.05, &[egui::Key::Enter]);
        // only the found one, with none of its neighbours
        assert_eq!(lifted(&app), BTreeSet::from([8]));
        assert!(app.flight.is_some() && app.filters.cut().is_empty());
        assert!(app.picks().is_empty() && app.published.is_empty() && app.focus().is_empty());
        draw(&mut app, &ctx, 2.1, 4.0);
        assert!(app.flight.is_none() && app.motion.is_none() && in_sight(&app));
        // one that finds nothing opens nothing
        let frame = app.layout.of(View::Tasks).frame;
        app.filters.text.query = "zzz".into();
        press(&mut app, &ctx, 5.0, &[egui::Key::Enter]);
        draw(&mut app, &ctx, 5.05, 7.0);
        assert!(app.levels.shown().len() == 1 && app.flight.is_none());
        assert_eq!(app.layout.of(View::Tasks).frame, frame);
    }

    #[test]
    fn the_view_goes_back_at_the_base_unless_the_owner_moved_it() {
        for moved in [false, true] {
            let ctx = egui::Context::default();
            let mut app = filtered_page(&ctx);
            let frame = |app: &App| app.layout.of(View::Tasks).frame.unwrap();
            let was = frame(&app);
            app.filters.chips.bug = true;
            press(&mut app, &ctx, 0.95, &[egui::Key::Enter]);
            draw(&mut app, &ctx, 1.0, 3.0);
            let there = frame(&app);
            assert_ne!(was, there);
            if moved {
                app.way.stay();
            }
            // the chip in the bar is the one of the level: a click takes the level back
            press(&mut app, &ctx, 3.9, &[]);
            app.free_row(Facet::Kind, 4.0);
            assert!(app.filters.chips.bug, "its value is a pick again");
            app.filters.chips.bug = false;
            draw(&mut app, &ctx, 4.0, 6.0);
            assert!(app.lifts.is_empty() && app.flight.is_none() && !app.way.homing);
            let want = if moved { there } else { was };
            let got = frame(&app);
            let far = |a: f32, b: f32| (a - b).abs() > 0.5;
            assert!(
                !far(got.0 * 100.0, want.0 * 100.0) && !far(got.1, want.1) && !far(got.2, want.2),
                "{moved}: {got:?} {want:?}"
            );
        }
    }

    #[test]
    fn the_look_the_page_opens_with_is_no_level_nor_does_midnight_open_one() {
        let ctx = egui::Context::default();
        let mut app = filtered_page(&ctx);
        app.open_filters(1_798_600_000);
        draw(&mut app, &ctx, 1.0, 2.0);
        // the interval goes on by itself
        app.open_filters(1_798_600_000 + 86400);
        draw(&mut app, &ctx, 2.0, 3.0);
        assert!(app.way.due.is_none() && app.levels.shown().is_empty() && app.lifts.is_empty());
        assert!(app.way.before.is_none());
    }

    #[test]
    fn a_search_on_a_focus_is_a_level_above_it_and_esc_goes_down_one_by_one() {
        let ctx = egui::Context::default();
        let mut app = filtered_page(&ctx);
        app.input.edges.retain(|e| *e != (4, 5));
        app.updates += 1;
        focus_wide(&mut app, 8, 1.0);
        draw(&mut app, &ctx, 1.0, 3.0);
        let focus = BTreeSet::from([1, 5, 6, 7, 8]);
        assert_eq!(lifted(&app), focus);
        let first = ends(&app);
        // a preview looks only in the focused tree: 2 is not there
        slash(&mut app, &ctx);
        frame(&mut app, &ctx, vec![typed("t")]);
        assert_eq!(lit(&app), Some(focus.clone()));
        assert_eq!(app.levels.shown().len(), 1);
        frame(&mut app, &ctx, vec![typed("6")]);
        press(&mut app, &ctx, 4.0, &[egui::Key::Enter]);
        draw(&mut app, &ctx, 4.05, 6.0);
        assert_eq!((app.levels.shown().len(), app.lifts.len()), (2, 2));
        assert_eq!(lifted(&app), BTreeSet::from([6]));
        assert_eq!(ends(&app)[&6], first[&6], "it stays where it was");
        assert!(app.overlay.is_none() && in_sight(&app));
        // a preview goes before the level
        app.filters.text.query = "zzz".into();
        press(&mut app, &ctx, 6.05, &[egui::Key::Escape]);
        assert!(app.filters.cut().is_empty() && app.levels.shown().len() == 2);
        press(&mut app, &ctx, 6.1, &[egui::Key::Escape]);
        draw(&mut app, &ctx, 6.15, 8.0);
        assert_eq!((lifted(&app), ends(&app)), (focus, first));
        assert_eq!(one(&app), Some(8));
        assert!(app.motion.is_none() && in_sight(&app));
        press(&mut app, &ctx, 8.05, &[egui::Key::Escape]);
        draw(&mut app, &ctx, 8.1, 10.0);
        assert!(app.levels.shown().is_empty() && app.lifts.is_empty());
    }

    #[test]
    fn a_click_beside_the_layer_goes_to_the_base_and_one_inside_keeps_it() {
        let ctx = egui::Context::default();
        let mut app = filtered_page(&ctx);
        focus_wide(&mut app, 8, 1.0);
        draw(&mut app, &ctx, 1.0, 3.0);
        app.focus_on(7, 3.0);
        draw(&mut app, &ctx, 3.0, 5.0);
        assert_eq!(app.lifts.len(), 2);
        // the page has the graph at its corner: just inside a corner of the frame of the layer, and just out of it
        let frame = around(&app.lifts[1].at);
        let (zoom, x, y) = app.layout.of(View::Tasks).frame.unwrap();
        let on_page = |at: egui::Pos2| (at.to_vec2() * zoom + egui::vec2(x, y)).to_pos2();
        let corner = frame.left_top();
        assert_eq!(app.golden(), BTreeSet::from([7]));
        app.filters.chips.todo = true;
        app.filtered_by = app.filters.cut();
        // inside: the picks and the mark of the focus go, the layer, the view and the filters stay
        click_at(&mut app, &ctx, on_page(corner + egui::vec2(8.0, 8.0)));
        assert_eq!((app.levels.shown().len(), app.lifts.len()), (2, 2));
        assert!(app.picks().is_empty() && app.golden().is_empty());
        assert!(app.filters.chips.todo && app.flight.is_none());
        assert_eq!(app.layout.of(View::Tasks).frame, Some((zoom, x, y)));
        // a focus marks its tasks again
        app.focus_on(7, 6.0);
        draw(&mut app, &ctx, 6.0, 8.0);
        assert_eq!(app.golden(), BTreeSet::from([7]));
        let (zoom, x, y) = app.layout.of(View::Tasks).frame.unwrap();
        let out = (corner - egui::vec2(8.0, 8.0)).to_vec2() * zoom + egui::vec2(x, y);
        click_at(&mut app, &ctx, out.to_pos2());
        assert!(app.levels.shown().is_empty() && app.lifts.is_empty() && app.picks().is_empty());
    }

    #[test]
    fn at_the_tenth_level_nothing_opens_and_the_page_says_so() {
        let ctx = egui::Context::default();
        let mut app = filtered_page(&ctx);
        let cut = |app: &App| Cut {
            texts: Values::texts(["t"].into_iter(), false),
            ..app.filters.cut()
        };
        for i in 0..levels::DEPTH {
            assert!(app.open_filter(cut(&app), i as f64), "{i}");
        }
        assert!(!app.open_filter(cut(&app), 20.0));
        app.focus_on(8, 20.0);
        assert_eq!(
            (app.levels.shown().len(), app.selected),
            (levels::DEPTH, None)
        );
        let text = "10 levels are the limit: go down one first";
        press(&mut app, &ctx, 20.1, &[]);
        assert_eq!(app.notice.unwrap().0, text);
        press(&mut app, &ctx, 23.1, &[]);
        assert!(app.notice.is_none());
    }

    /// The texts of the filters in the bar, after a click on `text`.
    fn click_filter(app: &mut App, text: &str) -> Vec<String> {
        let texts = click_text(text, |ui| app.filters_ui(ui));
        texts.into_iter().map(|(t, _)| t).collect()
    }

    #[test]
    fn the_button_makes_one_level_and_a_click_on_its_chip_takes_it_back() {
        let mut app = app(FOUR);
        // with no pick the button stands where it will be, and does nothing
        click_filter(&mut app, "apply");
        assert!(app.levels.shown().is_empty());
        click_filter(&mut app, "backlog");
        let texts = click_filter(&mut app, "done");
        assert!(texts.contains(&"apply · 2 tasks".to_string()), "{texts:?}");
        click_filter(&mut app, "apply · 2 tasks");
        // both values widen the one level
        assert_eq!(app.levels.shown().len(), 1);
        assert_eq!(app.levels.data(), Some(&HashSet::from([2, 3])));
        assert!(app.filters.cut().is_empty());
        // another row is a level on it
        click_filter(&mut app, "bug");
        click_filter(&mut app, "apply · 1 task");
        assert_eq!(app.levels.shown().len(), 2);
        // a click on a value of the first level: its values are picks, and both levels are gone
        let texts = click_filter(&mut app, "done");
        assert!(app.levels.shown().is_empty());
        assert!(app.filters.chips.backlog && !app.filters.chips.done && !app.filters.chips.bug);
        assert!(texts.contains(&"apply · 1 task".to_string()));
        // with no value left there is nothing to apply
        let texts = click_filter(&mut app, "backlog");
        assert!(texts.contains(&"apply".to_string()));
        // nothing is found: the button is off
        click_filter(&mut app, "rip");
        click_filter(&mut app, "nothing matches");
        assert!(app.levels.shown().is_empty() && app.filters.chips.rip);
    }

    /// Where `text` is in the list of the layers, and not on a card or in a bar.
    fn layer_at(app: &mut App, ctx: &egui::Context, text: &str) -> Option<egui::Pos2> {
        let mut all = texts_at(app, ctx, text).into_iter();
        all.rfind(|p| p.y < 200.0)
    }

    /// Clicks `text` in the list of the layers, with shift when `shift` is true.
    fn click_layer(app: &mut App, ctx: &egui::Context, text: &str, shift: bool) {
        // a list that has just come takes a frame to know its size
        for _ in 0..2 {
            frame(app, ctx, vec![]);
        }
        let pos = layer_at(app, ctx, text).unwrap_or_else(|| panic!("no `{text}`"));
        click_with(app, ctx, pos, shift);
    }

    fn click_with(app: &mut App, ctx: &egui::Context, pos: egui::Pos2, shift: bool) {
        let modifiers = match shift {
            true => egui::Modifiers::SHIFT,
            false => egui::Modifiers::NONE,
        };
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers,
        };
        let keys = |m| egui::Event::ModifiersChanged(m);
        frame(
            app,
            ctx,
            vec![keys(modifiers), egui::Event::PointerMoved(pos)],
        );
        frame(app, ctx, vec![button(true)]);
        frame(app, ctx, vec![button(false)]);
        frame(app, ctx, vec![keys(egui::Modifiers::NONE)]);
    }

    /// Presses enter with ctrl.
    fn hit_ctrl_enter(app: &mut App, ctx: &egui::Context) {
        let modifiers = egui::Modifiers::CTRL;
        let key = |pressed| egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        };
        let keys = |m| egui::Event::ModifiersChanged(m);
        frame(app, ctx, vec![keys(modifiers), key(true)]);
        frame(app, ctx, vec![key(false), keys(egui::Modifiers::NONE)]);
    }

    fn open_text(app: &mut App, text: &str) {
        let cut = Cut {
            texts: Values::texts([text].into_iter(), false),
            ..Default::default()
        };
        assert!(app.open_filter(cut, 1.0));
    }

    /// The names of the saved layers, and how many levels are over the base.
    fn rows(app: &App) -> (Vec<Option<&str>>, usize) {
        let names = app.levels.saved().iter().map(|s| s.name.as_deref());
        (names.collect(), app.levels.stack().len())
    }

    #[test]
    fn the_list_goes_to_a_level_and_has_a_row_for_each_saved_layer() {
        let ctx = egui::Context::default();
        let mut app = filtered_page(&ctx);
        // a closed bar leaves no other chip of the texts on the page
        app.right_open = false;
        // the base is there with no level, and a click on it changes nothing
        let was = app.levels.changes;
        click_layer(&mut app, &ctx, "all", false);
        assert_eq!((app.levels.changes, rows(&app)), (was, (vec![], 0)));
        // the count is right of the chip
        let beside = |app: &mut App, name: &str, count: &str| {
            let name = text_at(app, &ctx, name).unwrap();
            let count = text_at(app, &ctx, count).unwrap_or_else(|| panic!("no `{count}`"));
            assert!(
                count.x > name.x && (count.y - name.y).abs() < 4.0,
                "{name} {count}"
            );
        };
        beside(&mut app, "all", "8");
        focus_wide(&mut app, 8, 1.0);
        beside(&mut app, "all", "8");
        assert!(text_at(&mut app, &ctx, "1 of 8").is_some());
        open_text(&mut app, "t");
        open_text(&mut app, "t6");
        click_layer(&mut app, &ctx, "t", false);
        assert_eq!(rows(&app), (vec![], 2), "what is above goes");
        // the picks are saved with the levels under them
        app.filters.text.query = "t7".into();
        assert!(app.save_picks(2.0));
        assert_eq!(
            (rows(&app), app.levels.data()),
            ((vec![None], 0), Some(&HashSet::from([7])))
        );
        assert!(app.filters.cut().is_empty());
        let under = |app: &mut App, up: &str, down: &str| {
            let (up, down) = (layer_at(app, &ctx, up), layer_at(app, &ctx, down));
            assert!(down.unwrap().y - up.unwrap().y > LAYERS_ROW * 0.7);
        };
        frame(&mut app, &ctx, vec![]);
        under(&mut app, "all", "t7");
        click_layer(&mut app, &ctx, "all", false);
        assert_eq!((rows(&app), app.levels.data()), ((vec![None], 0), None));
        // the tab of the tags has the list too
        app.set_view(View::Tags);
        click_layer(&mut app, &ctx, "t7", false);
        assert_eq!(app.levels.data(), Some(&HashSet::from([7])));
        // esc goes to every task, and the layer stays
        hit(&mut app, &ctx, egui::Key::Escape);
        assert_eq!((rows(&app), app.levels.data()), ((vec![None], 0), None));
    }

    #[test]
    fn selected_layers_get_a_name_and_become_one() {
        let ctx = egui::Context::default();
        let mut app = filtered_page(&ctx);
        app.right_open = false;
        for text in ["t", "t6", "6"] {
            open_text(&mut app, text);
        }
        // the base is no layer to save
        click_layer(&mut app, &ctx, "all", true);
        assert_eq!(app.layer_picks(), None);
        // the neighbours between the two chips are selected too, and esc takes only that back
        click_layer(&mut app, &ctx, "6", true);
        click_layer(&mut app, &ctx, "t", true);
        assert_eq!(app.layer_picks(), Some((None, 1, 3)));
        hit(&mut app, &ctx, egui::Key::Escape);
        assert_eq!((app.layer_picks(), rows(&app)), (None, (vec![], 3)));
        click_layer(&mut app, &ctx, "t", true);
        click_layer(&mut app, &ctx, "t6", true);
        hit_ctrl_enter(&mut app, &ctx);
        assert_eq!(app.naming.as_deref(), Some(""));
        // esc closes the input alone
        hit(&mut app, &ctx, egui::Key::Escape);
        assert!(app.naming.is_none() && app.layer_picks().is_some());
        assert_eq!(rows(&app), (vec![], 3));
        hit_ctrl_enter(&mut app, &ctx);
        frame(&mut app, &ctx, vec![]);
        frame(&mut app, &ctx, vec![typed("my r")]);
        hit(&mut app, &ctx, egui::Key::Enter);
        // the level above stays on it
        assert_eq!(rows(&app), (vec![Some("my r")], 1));
        assert!(app.naming.is_none() && app.layer_picks().is_none());
        // a saved layer alone gets another name; an empty one is the chips of its filters
        click_layer(&mut app, &ctx, "my r", true);
        hit_ctrl_enter(&mut app, &ctx);
        assert_eq!(app.naming.as_deref(), Some("my r"));
        app.naming = Some(" ".into());
        hit(&mut app, &ctx, egui::Key::Enter);
        assert_eq!(rows(&app), (vec![None], 1));
        assert_eq!(app.saved_values(&app.levels.saved()[0]).len(), 2);
    }

    #[test]
    fn ctrl_enter_saves_the_picks_and_the_layers_come_back_with_the_page() {
        let ctx = egui::Context::default();
        let mut app = filtered_page(&ctx);
        LAYOUT.with(|out| *out.borrow_mut() = Outbox::default());
        app.filters.chips.bug = true;
        hit_ctrl_enter(&mut app, &ctx);
        assert_eq!(rows(&app), (vec![None], 0), "a plain enter opens a level");
        // from the search, with the text that is typed there
        slash(&mut app, &ctx);
        frame(&mut app, &ctx, vec![typed("t8")]);
        hit_ctrl_enter(&mut app, &ctx);
        assert!(app.overlay.is_none());
        assert_eq!(rows(&app), (vec![None, None], 0));
        // with no pick there is nothing to save
        hit_ctrl_enter(&mut app, &ctx);
        assert_eq!(rows(&app), (vec![None, None], 0));
        frame(&mut app, &ctx, vec![]);
        let sent = take_layout(true).unwrap();
        let bases = sent.lines().filter(|l| l.starts_with("base "));
        assert_eq!(bases.count(), 2, "{sent}");
        let mut next = filtered_page(&ctx);
        send(Msg::Layout(sent));
        frame(&mut next, &ctx, vec![]);
        assert_eq!(rows(&next), (vec![None, None], 0));
        let id = next.levels.saved()[1].id;
        next.go(Some(id), 0, 1.0);
        assert_eq!(next.levels.data(), Some(&HashSet::from([8])));
    }

    #[test]
    fn the_x_of_a_saved_layer_deletes_it() {
        let ctx = egui::Context::default();
        let mut app = filtered_page(&ctx);
        app.right_open = false;
        app.filters.text.query = "t7".into();
        assert!(app.save_picks(1.0));
        for _ in 0..2 {
            frame(&mut app, &ctx, vec![]);
        }
        assert!(text_at(&mut app, &ctx, "×").is_none());
        let pos = layer_at(&mut app, &ctx, "t7").unwrap();
        for _ in 0..2 {
            frame(&mut app, &ctx, vec![egui::Event::PointerMoved(pos)]);
        }
        let x = text_at(&mut app, &ctx, "×").unwrap();
        click_with(&mut app, &ctx, x + egui::vec2(2.0, 4.0), false);
        assert_eq!((rows(&app), app.levels.data()), ((vec![], 0), None));
    }

    #[test]
    fn a_level_has_the_chips_of_what_opened_it() {
        let app = app(FOUR);
        let text = |by| {
            let values = app.layer_values(Some(&levels::Level::new(by)));
            values.into_iter().map(|v| v.0).collect::<Vec<_>>()
        };
        let cut = Cut {
            texts: Values::texts(["a text that is longer than a chip"].into_iter(), false),
            tags: Values::new(BTreeSet::from(["ui".into(), "cli".into()]), false),
            chips: model::Chips {
                bug: true,
                done: true,
                low: true,
                ..Default::default()
            },
            presets: model::Presets::opening(),
            ..Default::default()
        };
        let want = [
            "a text that is longer t…",
            "cli",
            "ui",
            "done",
            "bug",
            "low",
            "last 3d",
        ];
        assert_eq!(text(levels::By::Filter(cut)), want);
        let span = model::Span {
            from: Some(1792321200),
            to: None,
        };
        let cut = Cut {
            span,
            ..Default::default()
        };
        assert_eq!(text(levels::By::Filter(cut)), ["2026-10-18 11:00 UTC -"]);
        let ids = BTreeSet::from([2]);
        assert_eq!(text(levels::By::Focus { ids, session: None }), ["b"]);
    }

    #[test]
    fn a_slider_of_the_time_opens_a_level_when_it_rests_and_a_chip_of_days_does_not() {
        let ctx = egui::Context::default();
        let mut app = filtered_page(&ctx);
        app.filters.span.set_from((1, 8), 5);
        press(&mut app, &ctx, 1.0, &[]);
        press(&mut app, &ctx, 1.2, &[]);
        app.filters.span.set_from((1, 8), 6);
        press(&mut app, &ctx, 1.25, &[]);
        press(&mut app, &ctx, 1.5, &[]);
        assert!(app.levels.shown().is_empty(), "it moved again");
        press(&mut app, &ctx, 1.6, &[]);
        assert_eq!(app.levels.data(), Some(&HashSet::from([6, 7, 8])));
        app.go_base(2.0);
        app.filters.presets = model::Presets::opening();
        draw(&mut app, &ctx, 2.0, 3.0);
        assert!(app.levels.shown().is_empty());
    }

    #[test]
    fn enter_in_the_empty_search_applies_the_tags_that_were_taken() {
        let ctx = egui::Context::default();
        let mut app = app(TAGS);
        frame(&mut app, &ctx, vec![]);
        slash(&mut app, &ctx);
        frame(&mut app, &ctx, vec![typed(":t")]);
        frame(&mut app, &ctx, vec![typed("lis")]);
        hit(&mut app, &ctx, egui::Key::Enter);
        assert!(
            app.levels.shown().is_empty() && app.overlay.is_some(),
            "it is only taken"
        );
        hit(&mut app, &ctx, egui::Key::Enter);
        assert_eq!(app.levels.data(), Some(&HashSet::from([2])));
        assert!(app.overlay.is_none() && app.levels.shown().len() == 1);
    }

    #[test]
    fn a_task_that_starts_to_match_joins_the_layer_and_a_held_view_stays() {
        let ctx = egui::Context::default();
        let mut app = filtered_page(&ctx);
        app.filters.chips.bug = true;
        press(&mut app, &ctx, 0.95, &[egui::Key::Enter]);
        draw(&mut app, &ctx, 1.0, 3.0);
        assert_eq!(lifted(&app), BTreeSet::from([8]));
        app.held = true;
        app.input.nodes.iter_mut().find(|t| t.id == 7).unwrap().kind = model::Kind::Bug;
        app.updates += 1;
        press(&mut app, &ctx, 3.05, &[]);
        assert_eq!(lifted(&app), BTreeSet::from([7, 8]));
        assert!(app.flight.is_none());
    }

    #[test]
    fn a_layer_follows_the_tasks_and_the_focused_card_stays() {
        let mut app = app(FOUR);
        focus_wide(&mut app, 2, 0.0);
        app.raise(0.0);
        let at = ends(&app)[&2];
        app.flight = None;
        // 4 blocks 2 from now on
        let more = FOUR.replace("[[1,2]", "[[4,2],[1,2]");
        app.apply(serde_json::from_str(&more).unwrap());
        app.hold_focus();
        app.raise(1.0);
        assert_eq!(
            lifted(&app),
            BTreeSet::from([1, 2, 3]),
            "a new blocker is folded"
        );
        assert_eq!(ends(&app)[&2], at);
        assert_eq!(app.flight, None);
    }

    /// Shows the page for one frame, with `events`.
    fn frame(app: &mut App, ctx: &egui::Context, events: Vec<egui::Event>) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1600.0, 900.0),
            )),
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            eframe::App::ui(app, ui, &mut eframe::Frame::_new_kittest())
        });
        out.textures_delta.clear();
    }

    #[test]
    fn a_click_on_the_icon_after_the_time_copies_the_id_and_selects_nothing() {
        /// The right end of the first time drawn on a card, on the screen.
        fn time_end(s: &egui::Shape) -> Option<egui::Pos2> {
            match s {
                egui::Shape::Vec(v) => v.iter().find_map(time_end),
                egui::Shape::Text(t) if t.galley.text().starts_with(&model::utc(1)) => {
                    Some(t.visual_bounding_rect().right_center())
                }
                _ => None,
            }
        }
        // the graph is beside the bar of the sessions, or has the corner of the page
        for (bar, focused) in [(true, false), (true, true), (false, false)] {
            let ctx = egui::Context::default();
            let mut app = app(FOUR);
            app.left_open = bar;
            let mut at = None;
            let mut show = |app: &mut App, events| {
                let size = egui::vec2(1600.0, 900.0);
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                    events,
                    ..Default::default()
                };
                let mut out = ctx.run_ui(input, |ui| {
                    eframe::App::ui(app, ui, &mut eframe::Frame::_new_kittest())
                });
                out.textures_delta.clear();
                out.shapes.iter().rev().find_map(|s| time_end(&s.shape))
            };
            if focused {
                app.focus_on(2, 0.0);
            }
            for _ in 0..200 {
                at = show(&mut app, Vec::new());
            }
            app.selected = None;
            let icon = at.expect("a card shows its time") + egui::vec2(9.0, 0.0);
            let button = |pressed| egui::Event::PointerButton {
                pos: icon,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::default(),
            };
            for event in [egui::Event::PointerMoved(icon), button(true), button(false)] {
                show(&mut app, vec![event]);
            }
            show(&mut app, Vec::new());
            assert!(app.copied.borrow().is_some(), "{bar} {focused} {icon:?}");
            assert_eq!(app.selected, None, "{bar} {focused}");
        }
    }

    #[test]
    fn a_pan_and_a_zoom_by_hand_keep_the_layer_and_esc_r_and_a_click_beside_it_land_it() {
        let at = |x: f32| egui::pos2(x, 700.0);
        let button = |x: f32, pressed: bool| egui::Event::PointerButton {
            pos: at(x),
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::default(),
        };
        let wheel = egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, 30.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: egui::Modifiers::default(),
        };
        let key = |key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::default(),
        };
        let pan = vec![
            vec![button(800.0, true)],
            vec![egui::Event::PointerMoved(at(850.0))],
            vec![egui::Event::PointerMoved(at(900.0))],
        ];
        let click = vec![vec![button(800.0, true)], vec![button(800.0, false)]];
        let two = Some(2);
        // what the owner does, then the focused and the selected task
        for (name, hand, left) in [
            ("pan", pan, (two, two)),
            ("wheel", vec![vec![wheel]], (two, two)),
            ("space", vec![vec![key(egui::Key::Space)]], (two, two)),
            ("esc", vec![vec![key(egui::Key::Escape)]], (None, two)),
            ("r", vec![vec![key(egui::Key::R)]], (None, two)),
            ("click", click, (None, None)),
        ] {
            let ctx = egui::Context::default();
            let mut app = app(FOUR);
            for _ in 0..3 {
                frame(&mut app, &ctx, vec![egui::Event::PointerMoved(at(800.0))]);
            }
            focus_wide(&mut app, 2, 0.0);
            frame(&mut app, &ctx, Vec::new());
            assert_eq!((one(&app), lifted(&app).len()), (two, 3), "{name}");
            for events in hand {
                frame(&mut app, &ctx, events);
            }
            frame(&mut app, &ctx, Vec::new());
            assert_eq!((one(&app), app.selected), left, "{name}");
            // to the base the view goes back by itself, but with `r`, which fits it
            let home = ["esc", "click"].contains(&name);
            assert_eq!(
                (app.flight.is_some(), app.way.homing),
                (home, home),
                "{name}"
            );
            assert_eq!(!app.lifts.is_empty(), left.0.is_some(), "{name}");
            assert_eq!(app.held, ["pan", "wheel"].contains(&name), "{name}");
            // a new focus takes the view again
            app.focus_on(1, 0.0);
            assert!(app.flight.is_some() && !app.held);
        }
    }

    /// Shows the page for one frame at the time `at`, with the keys `keys` pressed.
    fn press(app: &mut App, ctx: &egui::Context, at: f64, keys: &[egui::Key]) {
        let events = keys.iter().map(|key| egui::Event::Key {
            key: *key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        });
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1600.0, 900.0),
            )),
            time: Some(at),
            events: events.collect(),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            eframe::App::ui(app, ui, &mut eframe::Frame::_new_kittest())
        });
        out.textures_delta.clear();
    }

    /// The graph `FOUR` with the sessions `lists` (the json of `sessions`, `planned`, `history`)
    /// and, with `card`, a plan of the session `session` that proposes a task.
    fn with_session(app: &mut App, lists: &str, session: u64, card: bool) {
        let plan = format!(
            r#""plans":[{{"session":{session},"proposals":[{{"key":"p1","card":{},"title":"new"}}]}}],"#,
            model::TRANSIENT + 2
        );
        let json = FOUR.replacen(
            '{',
            &format!("{{{}{lists},", if card { &plan } else { "" }),
            1,
        );
        app.apply(serde_json::from_str(&json).unwrap());
        app.hold_focus();
    }

    /// A session of the Claude Code session `c` in the list `list`.
    fn session_in(list: &str, id: u64, tasks: &str, more: &str) -> String {
        format!(r#""{list}":[{{"id":{id},"claude":"c","tasks":[{tasks}]{more}}}]"#)
    }

    #[test]
    fn a_focused_session_is_followed_when_its_id_changes_with_its_status() {
        let c = model::TRANSIENT;
        let tasks = r#"{"id":3},{"id":4}"#;
        let ended = r#","ended":5,"block":"planned","saved":{"changed":[]}"#;
        for (name, next) in [
            ("implements", session_in("sessions", 3, tasks, "")),
            ("saved", session_in("planned", 3, tasks, ended)),
        ] {
            for pan in [false, true] {
                let mut app = App::blank();
                with_session(&mut app, &session_in("sessions", c, "", ""), c, true);
                app.focus_session(c, 1.0);
                app.follow(1.0);
                assert_eq!(*app.focus(), BTreeSet::from([c + 2]));
                app.flight = None;
                if pan {
                    app.step_down(1.0);
                }
                // the plan is written: for a moment the session has no card
                with_session(&mut app, &session_in("sessions", c, "", ""), c, false);
                app.follow(2.0);
                assert!(app.focus().is_empty() && app.shown_session().is_some());
                with_session(&mut app, &next, 3, false);
                app.follow(3.0);
                let tasks = BTreeSet::from([3, 4]);
                assert_eq!(app.shown_session().map(|s| s.id), Some(3), "{name}");
                assert_eq!(app.picks(), tasks, "{name}");
                if pan {
                    assert!(app.focus().is_empty() && app.flight.is_none(), "{name}");
                } else {
                    assert_eq!(*app.focus(), tasks, "{name}");
                    assert_eq!(app.flight, Some(Flight::new(3.0)), "{name}");
                }
            }
        }
        // the agent goes on in an older session of its conversation
        let mut app = App::blank();
        with_session(&mut app, &session_in("sessions", 4, tasks, ""), 4, false);
        app.focus_session(4, 1.0);
        with_session(&mut app, &session_in("sessions", 3, tasks, ""), 3, false);
        assert_eq!(app.shown_session().map(|s| s.id), Some(3));
        assert_eq!(*app.focus(), BTreeSet::from([3, 4]));
        // an ended session of the same conversation is other work
        let old = session_in("history", 1, r#"{"id":1}"#, r#","ended":5"#);
        with_session(&mut app, &old, 1, false);
        assert!(app.shown_session().is_none() && app.session_focus.is_none());
    }

    #[test]
    fn a_focused_session_stays_focused_through_every_status_with_one_id() {
        let mut app = App::blank();
        let tasks = r#"{"id":3},{"id":4}"#;
        let running = |more: &str| session_in("sessions", 3, tasks, more);
        with_session(&mut app, &running(r#","mode":"planning""#), 3, true);
        app.focus_session(3, 1.0);
        for next in [
            running(r#","mode":"plan ready","approve":true"#),
            running(r#","mode":"implementing""#),
            session_in("history", 3, tasks, r#","ended":5"#),
        ] {
            with_session(&mut app, &next, 3, false);
            assert_eq!(app.shown_session().map(|s| s.id), Some(3), "{next}");
            assert_eq!(*app.focus(), BTreeSet::from([3, 4]), "{next}");
        }
    }

    #[test]
    fn a_clicked_session_with_no_task_is_in_focus() {
        let bare = |app: &mut App| {
            with_session(app, &session_in("sessions", 9, "", ""), 9, false);
            app.focus_session(9, 1.0);
            app.hold_focus();
        };
        let focused = |app: &App| app.focused_session().map(|s| s.id);
        let mut app = App::blank();
        bare(&mut app);
        assert!(app.focus().is_empty() && app.flight.is_none());
        assert_eq!(focused(&app), Some(9));
        // Esc takes the border off, and the summary stays
        let ctx = egui::Context::default();
        press(&mut app, &ctx, 2.0, &[egui::Key::Escape]);
        assert_eq!(focused(&app), None);
        assert_eq!(app.shown_session().map(|s| s.id), Some(9));
        // a click on its card brings it back, another selection ends it
        app.focus_session(9, 3.0);
        assert_eq!(focused(&app), Some(9));
        app.click(1, false);
        app.hold_focus();
        assert!(focused(&app).is_none() && app.shown_session().is_none());
        // its first task gets the focus
        bare(&mut app);
        with_session(
            &mut app,
            &session_in("sessions", 9, r#"{"id":3}"#, ""),
            9,
            false,
        );
        assert_eq!(focused(&app), Some(9));
        assert_eq!(*app.focus(), BTreeSet::from([3]));
        // and one that is gone leaves nothing
        with_session(&mut app, r#""sessions":[]"#, 9, false);
        assert!(focused(&app).is_none());
    }

    #[test]
    fn a_session_keeps_its_summary_when_esc_ends_its_focus() {
        let mut app = planning();
        app.focus_session(1, 5.0);
        app.step_down(1.0);
        app.hold_focus();
        assert!(app.focus().is_empty() && app.shown_session().is_some());
        // what the plan adds is selected, and not focused
        let mut next = serde_json::from_str::<Input>(TWO).unwrap();
        next.sessions = app.input.sessions.clone();
        next.plans = app.input.plans.clone();
        next.plans[0].proposals[2].declined = false;
        app.apply(next);
        app.hold_focus();
        assert!(app.picks().contains(&(model::TRANSIENT + 6)));
        assert!(app.focus().is_empty() && app.shown_session().is_some());
        // another selection ends it
        app.click(1, false);
        app.hold_focus();
        assert!(app.shown_session().is_none());
    }

    #[test]
    fn a_focus_selects_its_task_and_outlives_the_selection() {
        let mut app = app(FOUR);
        app.focus_on(2, 5.0);
        app.hold_focus();
        assert_eq!((one(&app), app.selected), (Some(2), Some(2)));
        assert_eq!(app.flight, Some(Flight::new(5.0)));
        // only the task is selected; its cones are lit and the rest is faded
        assert_eq!(app.picks(), BTreeSet::from([2]));
        assert_eq!(lit(&app), Some(BTreeSet::from([1, 2, 3])));
        // a click on another card only selects it
        app.click(3, false);
        app.hold_focus();
        assert_eq!((one(&app), app.selected), (Some(2), Some(3)));
        // a focus replaces a multiselect
        app.click(4, true);
        app.focus_on(1, 6.0);
        assert_eq!((one(&app), app.picks()), (Some(1), BTreeSet::from([1])));
    }

    #[test]
    fn the_pointer_hovers_a_link_and_a_session_card() {
        let app = planning();
        let ctx = egui::Context::default();
        // what the pointer at `at` hovers: the link at the top, or the session card under it
        let hover = |at: egui::Pos2| {
            // the first frame lays the page out, the next one knows what is under the pointer
            for _ in 0..3 {
                app.links.hover.set(None);
                app.link_preview.set(None);
                app.session_hover.set(None);
                let size = egui::vec2(400.0, 600.0);
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                    events: vec![egui::Event::PointerMoved(at)],
                    ..Default::default()
                };
                let mut out = ctx.run_ui(input, |ui| {
                    app.task_link(ui, None, RichText::new("a long link to a task"), 4, false);
                    let s = app.input.sessions[0].clone();
                    app.session_block(ui, &s, &mut None, &mut None);
                });
                out.textures_delta.clear();
            }
            (app.links.hover.get(), app.session_hover.get())
        };
        let link = egui::pos2(30.0, 8.0);
        assert_eq!(hover(link), (Some(4), None));
        // down the left side of the session card, where no link is
        let side = |y: usize| egui::pos2(14.0, y as f32);
        let card = (20..200).step_by(6).map(side);
        let card = card.into_iter().find(|p| hover(*p) == (None, Some(1)));
        assert!(card.is_some(), "the session card is hovered");
    }

    #[test]
    fn an_id_in_a_text_is_a_link_with_the_card_of_its_task() {
        let ctx = egui::Context::default();
        let mut app = app(r#"{"nodes":[
                {"id":1798625557,"title":"one","state":"todo","body":"it needs **1798626267** and costs $4 or $5"},
                {"id":1798626267,"title":"the other","state":"done"},
                {"id":1798635384,"title":"third","state":"todo"}]}"#);
        app.selected = Some(1798625557);
        for _ in 0..3 {
            frame(&mut app, &ctx, vec![]);
        }
        let at = text_at(&mut app, &ctx, "1798626267").expect("the id is drawn by itself");
        assert_eq!(app.links.hover.get(), None);
        frame(&mut app, &ctx, vec![egui::Event::PointerMoved(at)]);
        frame(&mut app, &ctx, vec![]);
        assert_eq!(app.links.hover.get(), Some(1798626267));
        let click = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(&mut app, &ctx, vec![click(true)]);
        frame(&mut app, &ctx, vec![click(false)]);
        assert_eq!(one(&app), Some(1798626267));
    }

    #[test]
    fn a_hovered_link_adds_its_task_to_the_look_of_the_selection_only() {
        let mut app = app(FOUR);
        // no pick, no hover: nothing marked, nothing faded
        assert!(app.marked().is_empty());
        assert_eq!(lit(&app), None);
        // the hover alone: the task looks selected and its cones stay lit
        app.links.hover.set(Some(4));
        assert_eq!(app.marked(), BTreeSet::from([4]));
        assert_eq!(lit(&app), Some(BTreeSet::from([4])));
        assert!(app.picks().is_empty());
        assert_eq!(app.selected, None);
        // with a selection the hover adds to it: both look selected, both cones are lit
        app.selected = Some(1);
        assert_eq!(app.marked(), BTreeSet::from([1, 4]));
        assert_eq!(lit(&app), Some(BTreeSet::from([1, 2, 3, 4])));
        assert_eq!(app.picks(), BTreeSet::from([1]));
        // with a multiselect too
        app.multi = BTreeSet::from([2, 3]);
        assert_eq!(app.marked(), BTreeSet::from([2, 3, 4]));
        assert_eq!(app.picks(), BTreeSet::from([2, 3]));
        // the pointer leaves: the look of the picks is back
        app.links.hover.set(None);
        assert_eq!(app.marked(), app.picks());
        assert_eq!(lit(&app), Some(BTreeSet::from([1, 2, 3])));
    }

    #[test]
    fn a_hover_lights_the_whole_cones_whatever_the_filters_say() {
        let mut app = app(FOUR);
        // the todo chip leaves 2 and 3 out
        app.filters.chips.todo = true;
        assert_eq!(lit(&app), Some(BTreeSet::from([1, 4])));
        app.card_hover = Some(2);
        assert_eq!(lit(&app), Some(BTreeSet::from([1, 2, 3])));
        // beside a selection both cones are lit
        app.selected = Some(1);
        app.card_hover = Some(4);
        assert_eq!(lit(&app), Some(BTreeSet::from([1, 2, 3, 4])));
    }

    #[test]
    fn a_hover_and_a_pick_change_the_open_level_only() {
        let ctx = egui::Context::default();
        let mut app = chain();
        focus_wide(&mut app, 8, 0.0);
        focus_wide(&mut app, 7, 0.0);
        app.raise(0.0);
        assert_eq!(app.lifts.len(), 2);
        app.unpick();
        // the look of every card, by level, and the wires under the open level
        let looks = |app: &mut App| {
            app.paint();
            let graphs = std::iter::once(&app.graph).chain(app.lifts.iter().map(|l| &l.graph));
            let look = |g: &TaskGraph| -> Vec<_> {
                let nodes = g.nodes_iter();
                nodes
                    .map(|(_, n)| (n.payload().0, n.color(), n.selected()))
                    .collect()
            };
            graphs.map(look).collect::<Vec<_>>()
        };
        let ground = |app: &App| {
            let mut out = String::new();
            let mut drawn = ctx.run_ui(egui::RawInput::default(), |ui| {
                let area = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(9e3, 900.0));
                let shapes = app.ground_shapes(ui, area, &MetadataFrame::new(None));
                out = format!("{shapes:?}");
            });
            drawn.textures_delta.clear();
            out
        };
        let (was, under) = (looks(&mut app), ground(&app));
        // the first time a text is laid out differs from the next ones
        let under = if ground(&app) == under {
            under
        } else {
            ground(&app)
        };
        for act in [
            |app: &mut App| app.card_hover = Some(1),
            |app: &mut App| app.selected = Some(2),
            |app: &mut App| app.filters.chips.bug = true,
        ] {
            act(&mut app);
            let now = looks(&mut app);
            assert_eq!(now[..2], was[..2]);
            assert_eq!(ground(&app), under);
        }
        assert_ne!(looks(&mut app)[2], was[2], "the open level reacts");
    }

    #[test]
    fn a_right_click_on_a_card_opens_its_menu_and_a_choice_the_linked_window() {
        let ctx = egui::Context::default();
        let mut app = filtered_page(&ctx);
        // no other `t8` on the page than the one of the card
        (app.left_open, app.right_open) = (false, false);
        (0..60).for_each(|_| frame(&mut app, &ctx, vec![]));
        let press = |app: &mut App, pos, button| {
            let event = |pressed| egui::Event::PointerButton {
                pos,
                button,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            for e in [egui::Event::PointerMoved(pos), event(true), event(false)] {
                frame(app, &ctx, vec![e]);
            }
            (0..3).for_each(|_| frame(app, &ctx, vec![]));
        };
        let (left, right) = (egui::PointerButton::Primary, egui::PointerButton::Secondary);
        app.focus_on(8, 1.0);
        (0..200).for_each(|_| frame(&mut app, &ctx, vec![]));
        let level = app.levels.changes;
        app.unpick();
        let card = card_at(&mut app, &ctx, 8);
        press(&mut app, card, right);
        assert_eq!(app.menu, Some(8));
        assert!(app.marked().contains(&8) && app.picks().is_empty());
        // on macOS a click with ctrl is one too, and picks nothing
        hit(&mut app, &ctx, egui::Key::Escape);
        for (os, menu, picks) in [
            (egui::os::OperatingSystem::Mac, Some(8), 0),
            (egui::os::OperatingSystem::Nix, None, 1),
        ] {
            ctx.set_os(os);
            let ctrl = egui::Modifiers {
                ctrl: true,
                command: true,
                ..Default::default()
            };
            let event = |pressed| egui::Event::PointerButton {
                pos: card,
                button: left,
                pressed,
                modifiers: ctrl,
            };
            let keys = |m| egui::Event::ModifiersChanged(m);
            frame(
                &mut app,
                &ctx,
                vec![keys(ctrl), egui::Event::PointerMoved(card)],
            );
            frame(&mut app, &ctx, vec![event(true)]);
            frame(&mut app, &ctx, vec![event(false)]);
            frame(&mut app, &ctx, vec![keys(egui::Modifiers::NONE)]);
            assert_eq!((app.menu, app.picks().len()), (menu, picks), "{os:?}");
            // with no menu esc would close the level
            if app.menu.is_some() {
                hit(&mut app, &ctx, egui::Key::Escape);
            }
            app.unpick();
        }
        press(&mut app, card, right);
        assert_eq!(app.levels.changes, level);
        // a click beside it and esc close the menu, and no level
        let empty = egui::pos2(800.0, 880.0);
        press(&mut app, empty, left);
        assert_eq!((app.menu, app.levels.changes), (None, level));
        press(&mut app, card, right);
        hit(&mut app, &ctx, egui::Key::Escape);
        frame(&mut app, &ctx, vec![]);
        assert_eq!((app.menu, app.levels.changes), (None, level));
        // there is none beside the cards
        press(&mut app, empty, right);
        assert_eq!((app.menu, app.levels.changes), (None, level));
        for (name, link) in [("new prev", Link::Before), ("new next", Link::After)] {
            press(&mut app, card, right);
            let at = text_at(&mut app, &ctx, name).unwrap();
            press(&mut app, at, left);
            assert_eq!(app.menu, None);
            assert!(app.new_task.is_open(), "{name}");
            assert_eq!(app.new_task.links, [(link, 8)]);
            // no menu under an open window
            app.new_task.links.clear();
            hit(&mut app, &ctx, egui::Key::Escape);
            assert!(!app.new_task.is_open());
        }
        // a closed task is blocked by nothing new, and a card of a plan has no menu
        app.input
            .nodes
            .iter_mut()
            .for_each(|t| t.state = model::State::Done);
        press(&mut app, card, right);
        let at = text_at(&mut app, &ctx, "new prev").unwrap();
        press(&mut app, at, left);
        assert!(!app.new_task.is_open());
        hit(&mut app, &ctx, egui::Key::Escape);
        frame(&mut app, &ctx, vec![]);
        let plan = planning().input.nodes.iter().find_map(|t| t.plan.clone());
        assert!(plan.is_some());
        app.input
            .nodes
            .iter_mut()
            .for_each(|t| t.plan = plan.clone());
        press(&mut app, card, right);
        assert_eq!(app.menu, None);
    }

    /// Where the card of the task `id` of the open level is on the page.
    fn card_at(app: &mut App, ctx: &egui::Context, id: u64) -> egui::Pos2 {
        for y in (100..850).step_by(10) {
            for x in (20..1580).step_by(20) {
                let pos = egui::pos2(x as f32, y as f32);
                let eye = app.eye.unwrap();
                let on = (pos.to_vec2() - app.origin.unwrap().to_vec2() - eye.pan) / eye.zoom;
                if app.cards()[&id].shrink(20.0).contains(on.to_pos2()) {
                    frame(app, ctx, vec![egui::Event::PointerMoved(pos)]);
                    frame(app, ctx, vec![]);
                    assert_eq!(app.card_hover, Some(id));
                    return pos;
                }
            }
        }
        panic!("the card of {id} is not on the page");
    }

    #[test]
    fn a_hovered_card_looks_like_a_hovered_link_and_borrows_the_right_bar() {
        let mut app = app(FOUR);
        app.selected = Some(1);
        assert_eq!(app.shown_details(), Some(1));
        // the card of 4 under the pointer: lit with its cones, and its details in the bar
        app.card_hover = Some(4);
        assert_eq!(app.marked(), BTreeSet::from([1, 4]));
        assert_eq!(app.shown_details(), Some(4));
        assert!(app.previewing());
        // a hovered link of a session card previews too; the card wins when both are hovered
        app.card_hover = None;
        app.link_preview.set(Some(3));
        assert_eq!(app.shown_details(), Some(3));
        app.card_hover = Some(4);
        assert_eq!(app.shown_details(), Some(4));
        // a link of the right bar lights its card but does not take the bar
        app.card_hover = None;
        app.link_preview.set(None);
        app.links.hover.set(Some(2));
        assert_eq!(app.shown_details(), Some(1));
        assert!(!app.previewing());
        // the hover changes nothing that stays: the selection and the picks
        assert_eq!(app.selected, Some(1));
        assert_eq!(app.picks(), BTreeSet::from([1]));
        // with no selection a hover still previews, and the bar is empty again after it
        app.selected = None;
        app.links.hover.set(None);
        app.card_hover = Some(2);
        assert_eq!(app.shown_details(), Some(2));
        app.card_hover = None;
        assert_eq!(app.shown_details(), None);
    }

    #[test]
    fn space_and_the_fit_box_fit_the_picks_with_their_lit_cones() {
        let mut app = app(FOUR);
        // nothing picked: every card
        assert_eq!(app.fit_ids(), None);
        // a hover is no pick
        app.card_hover = Some(4);
        app.links.hover.set(Some(4));
        assert_eq!(app.fit_ids(), None);
        // a selection: the task and its cones, not the lone 4
        app.selected = Some(2);
        assert_eq!(app.fit_ids(), Some(HashSet::from([1, 2, 3])));
        // the filters cut no cone: 3 (done) is lit with the todo chip too
        app.filters.chips.todo = true;
        assert_eq!(app.fit_ids(), Some(HashSet::from([1, 2, 3])));
        app.filters.chips.todo = false;
        // a multiselect
        app.multi = BTreeSet::from([3, 4]);
        assert_eq!(app.fit_ids(), Some(HashSet::from([1, 2, 3, 4])));
    }

    #[test]
    fn the_first_fit_of_a_tab_takes_every_card() {
        let mut app = App::blank();
        app.apply(serde_json::from_str(FOUR).unwrap());
        app.rebuild();
        assert!(
            app.fit_once > 0 && app.fit_all,
            "the first picture fits everything"
        );
    }

    /// An app that got the graph `json` and whose cards stand in a row, 400 apart, in id order.
    fn app(json: &str) -> App {
        let mut app = App::blank();
        app.apply(serde_json::from_str(json).unwrap());
        let nodes: Vec<_> = app
            .graph
            .nodes_iter()
            .map(|(i, n)| (i, n.payload().0))
            .collect();
        for (i, id) in nodes {
            let at = egui::pos2(id as f32 * 400.0, 0.0);
            app.graph.node_mut(i).unwrap().set_location(at);
        }
        app
    }

    #[test]
    fn the_names_of_a_group_are_fuzzy_matched_the_closest_first() {
        let count = BTreeMap::from([("level", 3), ("cli", 9), ("delivery", 1), ("docs", 5)]);
        let none = BTreeSet::new();
        let names = |q: &str, chosen: &BTreeSet<String>| -> Vec<&str> {
            fit(&count, &[], chosen, q)
                .into_iter()
                .map(|(g, _)| g)
                .collect()
        };
        // no text: every name, the busiest first
        assert_eq!(names("", &none), ["cli", "docs", "level", "delivery"]);
        // letters in order, not next to each other; the prefix beats the scattered match
        assert_eq!(names("lv", &none), ["level", "delivery"]);
        assert_eq!(names("zz", &none), Vec::<&str>::new());
        // a chosen name is not offered again
        assert_eq!(
            names("lv", &BTreeSet::from(["level".to_string()])),
            ["delivery"]
        );
    }

    #[test]
    fn a_tag_is_found_by_what_it_means_after_the_ones_found_by_name() {
        let json = r#"{"nodes":[],"tags":[
            {"name":"ui","root":"dev/a","desc":"The page in a browser."},
            {"name":"docs","root":"dev/a","desc":"Texts, also of the cli."},
            {"name":"ui","root":"dev/b","desc":"The running site."}]}"#;
        let input: Input = serde_json::from_str(json).unwrap();
        let count = BTreeMap::from([("ui", 3), ("cli", 1), ("docs", 5)]);
        let names = |q: &str| -> Vec<&str> {
            let fit = fit(&count, &input.tags, &BTreeSet::new(), q);
            fit.into_iter().map(|(g, _)| g).collect()
        };
        assert_eq!(names("cli"), ["cli", "docs"]);
        assert_eq!(names("BROWSER"), ["ui"]);
        // the description of any project
        assert_eq!(names("running"), ["ui"]);
        // the hover names the projects only when there are several
        assert_eq!(
            model::tag_hint(&input.tags, "docs"),
            "Texts, also of the cli."
        );
        assert_eq!(
            model::tag_hint(&input.tags, "ui"),
            "dev/a: The page in a browser.\ndev/b: The running site."
        );
        assert_eq!(model::tag_hint(&input.tags, "cli"), "");
        // a graph with no descriptions is read too
        let none: Input = serde_json::from_str(r#"{"nodes":[]}"#).unwrap();
        assert!(none.tags.is_empty());
    }

    #[test]
    fn the_project_box_of_the_bar_lists_only_the_sessions_of_the_chosen_projects() {
        let mut app = app(
            r#"{"nodes":[{"id":1,"title":"alpha","state":"todo"},{"id":2,"title":"beta","state":"todo"},
                {"id":3,"title":"gamma","state":"todo"}],
                "edges":[],
                "sessions":[{"id":1,"root":"dev/a","tasks":[{"id":1}]}],
                "history":[{"id":2,"root":"dev/b","ended":5,"tasks":[{"id":2}]},
                    {"id":3,"root":"dev/a","ended":6,"tasks":[{"id":3}]}]}"#,
        );
        let ids = |a: &App| {
            let [r, _, h] = a.visible_sessions();
            (
                r.iter().map(|s| s.id).collect::<Vec<_>>(),
                h.iter().map(|s| s.id).collect::<Vec<_>>(),
            )
        };
        assert_eq!(
            session_counts(&app.input),
            BTreeMap::from([("dev/a", 2), ("dev/b", 1)])
        );
        assert_eq!(ids(&app), (vec![1], vec![2, 3]));
        app.session_projects.sel.insert("dev/a".into());
        assert_eq!(ids(&app), (vec![1], vec![3]));
        app.session_projects.sel.insert("dev/b".into());
        assert_eq!(ids(&app), (vec![1], vec![2, 3]));
        // a session is of one project: none is of both
        app.session_projects.all = true;
        assert_eq!(ids(&app), (vec![], vec![]));
        app.session_projects.all = false;
        // the text and the projects narrow each other
        app.session_text.query = "gamma".into();
        assert_eq!(ids(&app), (vec![], vec![3]));
        app.session_projects.sel.remove("dev/a");
        assert_eq!(ids(&app), (vec![], vec![]));
    }

    #[test]
    fn the_search_of_the_sessions_lists_only_the_matching_ones_and_keeps_the_page() {
        let mut app = app(
            r#"{"nodes":[{"id":1,"title":"alpha","state":"todo"},{"id":2,"title":"beta","state":"todo"}],
                "edges":[],
                "sessions":[{"id":1,"tasks":[{"id":1}]}],
                "history":[{"id":2,"ended":5,"tasks":[{"id":2}]}]}"#,
        );
        let ids = |a: &App| {
            let [r, _, h] = a.visible_sessions();
            (
                r.iter().map(|s| s.id).collect::<Vec<_>>(),
                h.iter().map(|s| s.id).collect::<Vec<_>>(),
            )
        };
        assert_eq!(ids(&app), (vec![1], vec![2]));
        let before = lit(&app);
        app.session_text.query = "BETA".into();
        assert_eq!(ids(&app), (vec![], vec![2]));
        app.session_text.query = "alpha".into();
        assert_eq!(ids(&app), (vec![1], vec![]));
        app.session_text.take_text();
        app.session_text.query = "beta".into();
        assert_eq!(ids(&app), (vec![1], vec![2]), "any of the two texts");
        app.session_text.all = true;
        assert_eq!(ids(&app), (vec![], vec![]), "both texts");
        app.session_text = Pick::default();
        app.session_text.query = "nothing like it".into();
        assert_eq!(ids(&app), (vec![], vec![]));
        // the page does not notice it
        assert_eq!(lit(&app), before);
    }

    /// Where the cards of the graph are, by id.
    fn places(app: &App) -> BTreeMap<u64, (i32, i32)> {
        let at =
            |n: &egui_graphs::Node<_, _, _, _, _>| (n.location().x as i32, n.location().y as i32);
        app.graph
            .nodes_iter()
            .map(|(_, n)| (n.payload().0, at(n)))
            .collect()
    }

    /// What `keep_layout` does after a frame, without the frame: the places of the cards are the
    /// layout of the open tab.
    fn keep(app: &mut App) {
        let cards: Vec<_> = app
            .graph
            .nodes_iter()
            .map(|(_, n)| (n.payload().0, layout::place(n.location().x, n.location().y)))
            .collect();
        let mut out = Outbox::default();
        app.layout
            .keep(app.view, (1.0, 0.0, 0.0), cards.into_iter(), &mut out, 0.0);
    }

    #[test]
    fn no_wire_is_left_when_the_last_card_leaves_the_tree() {
        let mut app = app(TWO);
        app.route();
        assert_eq!(app.wires.len(), 1);
        // a replay that has revealed nothing yet takes every card out in place
        draw_only(&mut app, &[]);
        assert!(app.grow());
        assert_eq!(app.graph.nodes_iter().count(), 0);
        app.route();
        assert!(
            app.wires.is_empty(),
            "the wires of the cards that left stay"
        );
    }

    #[test]
    fn the_tab_of_the_tags_counts_what_passes_and_leaves_the_tasks_alone() {
        const TAGGED: &str = r#"{"all":true,"nodes":[
            {"id":1,"title":"a","state":"todo","root":"p","tags":["cli"]},
            {"id":2,"title":"b","state":"done","root":"p","tags":["ui"]},
            {"id":3,"title":"c","state":"todo","root":"p","tags":["ui"]}],
            "edges":[[1,2]],"tags":[{"name":"ui","root":"p","desc":"the page"}]}"#;
        let count = |app: &App, name: &str| app.tag_view.tags.find("p", name).map(|n| n.count);
        let mut app = app(TAGGED);
        keep(&mut app);
        app.click(1, false);
        let before = places(&app);
        let ctx = egui::Context::default();
        app.set_view(View::Tags);
        frame(&mut app, &ctx, vec![]);
        assert_eq!((count(&app, "cli"), count(&app, "ui")), (Some(1), Some(2)));
        assert_eq!(app.wires.len(), 1, "cli > ui");
        assert_eq!(app.published, BTreeSet::from([1]), "only tasks are picked");
        assert!(app.layout.of(View::Tags).frame.is_some());
        assert!(app.layout.of(View::Tags).at.is_empty());
        // the card of the right bar
        app.tag_view.selected = Some(("p".into(), "ui".into()));
        assert_eq!(app.shown_tag().map(|n| n.name.as_str()), Some("ui"));
        assert_eq!(model::meaning(&app.input.tags, "p", "ui"), Some("the page"));
        assert_eq!(app.fit_ids().map(|ids| ids.len()), Some(2));
        // an update and a filter change the numbers, also with every task drawn in the other tabs
        app.apply(serde_json::from_str(&TAGGED.replace("\"cli\"", "\"ui\"")).unwrap());
        frame(&mut app, &ctx, vec![]);
        assert_eq!((count(&app, "cli"), count(&app, "ui")), (None, Some(3)));
        app.apply(serde_json::from_str(TAGGED).unwrap());
        app.filters.chips.todo = true;
        frame(&mut app, &ctx, vec![]);
        assert_eq!((count(&app, "cli"), count(&app, "ui")), (Some(1), Some(1)));
        assert_eq!(app.shown_tag(), None, "a filter drops the selection");
        assert!(app.wires.is_empty(), "the link had a done end");
        app.filters.chips.todo = false;
        // the tasks are where they were
        app.set_view(View::Tasks);
        assert_eq!(places(&app), before);
        // a focus of a task from a bar needs the cards of the tasks
        app.set_view(View::Tags);
        app.focus_on(3, 0.0);
        assert_eq!(app.view, View::Tasks);
        assert_eq!(one(&app), Some(3));
    }

    #[test]
    fn the_first_picture_of_a_tab_is_laid_out_and_fitted_and_a_later_one_is_not() {
        let mut app = App::blank();
        app.apply(serde_json::from_str(TWO).unwrap());
        assert!(app.auto && app.fit_once > 0, "nothing is kept yet");
        // the owner sees it, moves the cards: that is the layout now
        let mut app = self::app(TWO);
        keep(&mut app);
        app.fit_once = 0;
        // a link goes away in the data: the graph is built again, and nothing moves
        let unlinked = TWO.replace("[[1,2]]", "[]");
        app.apply(serde_json::from_str(&unlinked).unwrap());
        assert!(!app.auto && app.fit_once == 0);
        assert_eq!(places(&app), BTreeMap::from([(1, (400, 0)), (2, (800, 0))]));
        // the other tab was never shown: its first picture is laid out and fitted
        app.set_view(View::Areas);
        assert!(app.auto && app.fit_once > 0 && app.restore_frame);
        // back in the tree the cards are where they were, and the view is not fitted
        keep(&mut app);
        app.fit_once = 0;
        app.set_view(View::Tasks);
        assert!(!app.auto && app.fit_once == 0 && app.restore_frame);
        assert_eq!(places(&app), BTreeMap::from([(1, (400, 0)), (2, (800, 0))]));
    }

    #[test]
    fn a_card_comes_back_where_the_owner_left_it_and_a_new_one_near_its_links() {
        let mut app = app(TWO);
        keep(&mut app);
        // a replay takes a card out and brings it back: in place both times
        draw_only(&mut app, &[1]);
        assert!(app.grow());
        assert_eq!(places(&app), BTreeMap::from([(1, (400, 0))]));
        app.replay = None;
        assert!(app.grow());
        assert_eq!(places(&app), BTreeMap::from([(1, (400, 0)), (2, (800, 0))]));
        // a task that was never drawn comes with the data: its tree is drawn again from its
        // top-left corner, in levels one step apart
        let more = TWO
            .replace("}],", r#"},{"id":3,"title":"c","state":"todo"}],"#)
            .replace("[[1,2]]", "[[1,2],[2,3]]");
        app.apply(serde_json::from_str(&more).unwrap());
        let at = places(&app);
        let step = at[&2].0 - at[&1].0;
        assert_eq!(at[&1], (400, 0), "the corner stays");
        assert!(step > 0 && at[&3] == (at[&2].0 + step, 0), "{at:?}");
    }

    #[test]
    fn a_new_tree_draws_above_the_older_ones_and_a_grown_one_pushes_only_what_it_meets() {
        let mut app = app(FOUR);
        keep(&mut app);
        app.selected = Some(2);
        app.multi = BTreeSet::from([2, 4]);
        app.fit_once = 0;
        let before = places(&app);
        let frame = app.layout.of(app.view).frame;
        // an unlinked task: at the first place, at the first level; the tree it meets makes room
        let more = FOUR.replace("}],", r#"},{"id":5,"title":"e","state":"todo"}],"#);
        app.apply(serde_json::from_str(&more).unwrap());
        let at = places(&app);
        assert_eq!(at[&5], before[&1], "{at:?}");
        for id in [1, 2, 3] {
            assert_eq!(at[&id], (before[&id].0, before[&id].1 + 136), "{id}");
        }
        assert_eq!(at[&4], before[&4], "it does not meet the new one");
        // the owner's view is not touched
        assert_eq!(app.selected, Some(2));
        assert_eq!(app.multi, BTreeSet::from([2, 4]));
        assert_eq!(app.fit_once, 0);
        assert_eq!(app.layout.of(app.view).frame, frame);
        // 5 now blocks 4 and a second child of 1 comes: the one tree has two cards in a level and
        // the lone card 4 would sit in it: nothing overlaps
        let joined = more
            .replace("}],", r#"},{"id":6,"title":"f","state":"todo"}],"#)
            .replace("[[1,2],[2,3]]", "[[1,2],[2,3],[1,6],[5,4]]");
        app.apply(serde_json::from_str(&joined).unwrap());
        let at = places(&app);
        let cards: Vec<_> = at.values().collect();
        for (i, a) in cards.iter().enumerate() {
            for b in &cards[i + 1..] {
                assert!(a != b, "two cards on one place: {at:?}");
            }
        }
        assert_eq!(app.selected, Some(2));
        assert_eq!(app.fit_once, 0);
    }

    #[test]
    fn a_new_tree_goes_first_in_its_project_and_pushes_the_rest_and_the_next_project() {
        let task = |id: u64, p: &str| {
            format!(r#"{{"id":{id},"title":"t","state":"draft","projects":["{p}"]}}"#)
        };
        let graph = |t: &[String]| format!(r#"{{"nodes":[{}],"edges":[]}}"#, t.join(","));
        let mut nodes = vec![task(1, "b"), task(2, "a"), task(3, "b")];
        let mut app = App::blank();
        // the order of the first layout: `a`, then `b`, in it the newest first
        app.apply(serde_json::from_str(&graph(&nodes)).unwrap());
        let ids: Vec<u64> = app.graph.nodes_iter().map(|(_, n)| n.payload().0).collect();
        assert_eq!(ids, [2, 3, 1]);
        app.layout = Layout::parse(
            "view tasks 1 0 0\ncard tasks 2 0 0\ncard tasks 1 0 272\ncard tasks 3 0 544\n",
        );
        app.rebuild();
        nodes.push(task(4, "a"));
        app.apply(serde_json::from_str(&graph(&nodes)).unwrap());
        let at = places(&app);
        assert_eq!((at[&4], at[&2]), ((0, 0), (0, 136)), "first in its project");
        // `b` goes just clear of it, and what it does not meet stays
        let below = 136 + (card::H + PROJECT_GAP) as i32;
        assert_eq!((at[&1], at[&3]), ((0, below), (0, 544)));
        // each has its area, round its cards; the ones of two projects do not touch
        let areas = app.project_areas();
        let names: Vec<&str> = areas.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(names, ["a", "b"]);
        let half = card::H / 2.0;
        assert_eq!((areas[0].1.min.y, areas[0].1.max.y), (-half, 136.0 + half));
        assert!(areas[1].1.min.y - areas[0].1.max.y >= 2.0 * areas::AREA_PAD);
        // a project nobody has yet goes last
        nodes.push(task(5, "0"));
        app.apply(serde_json::from_str(&graph(&nodes)).unwrap());
        assert_eq!(places(&app)[&5].1, 544 + (card::H + PROJECT_GAP) as i32);
    }

    #[test]
    fn an_area_is_one_shape_and_its_name() {
        let mut app = App::blank();
        for gradient in [true, false] {
            app.gradient = gradient;
            let mut out = egui::Context::default().run_ui(egui::RawInput::default(), |ui| {
                let bounds =
                    egui::Rect::from_min_size(egui::pos2(50.0, 50.0), egui::vec2(300.0, 200.0));
                let at = egui::Align2::LEFT_TOP;
                app.draw_area(ui, ui.max_rect(), bounds, "a", Color32::RED, at);
            });
            out.textures_delta.clear();
            let shapes = std::mem::take(&mut out.shapes);
            let boxes = shapes.iter().filter_map(|s| match &s.shape {
                egui::Shape::Rect(r) => Some(r.blur_width > 0.0),
                _ => None,
            });
            // a layer more is the whole area painted once more, in every frame
            assert_eq!(boxes.collect::<Vec<_>>(), [gradient]);
        }
    }

    #[test]
    fn a_card_is_drawn_only_when_a_part_of_it_is_in_view() {
        let app = app(r#"{"nodes":[{"id":1,"title":"a","state":"todo"}]}"#);
        let mut node = app.graph.nodes_iter().next().unwrap().1.clone();
        let mut drawn = |pan: egui::Vec2| {
            let mut count = 0;
            let mut out = egui::Context::default().run_ui(egui::RawInput::default(), |ui| {
                let view =
                    egui::Rect::from_min_size(egui::pos2(100.0, 100.0), egui::vec2(400.0, 300.0));
                let mut meta = MetadataFrame::new(None);
                // the pan puts the middle of the card there
                (meta.zoom, meta.pan) = (1.0, pan);
                node.set_location(egui::Pos2::ZERO);
                let props = node.props().clone();
                egui_graphs::DisplayNode::<_, (), petgraph::Directed, u32>::update(
                    node.display_mut(),
                    &props,
                );
                let ctx = egui_graphs::DrawContext {
                    ctx: ui.ctx(),
                    painter: &ui.painter_at(view),
                    style: &SettingsStyle::new(),
                    is_directed: true,
                    meta: &meta,
                };
                count = egui_graphs::DisplayNode::<_, (), petgraph::Directed, u32>::shapes(
                    node.display_mut(),
                    &ctx,
                )
                .len();
            });
            out.textures_delta.clear();
            count
        };
        let (w, h) = card::size();
        assert!(drawn(egui::vec2(300.0, 250.0)) > 0, "inside");
        assert!(drawn(egui::vec2(101.0 - w / 2.0, 250.0)) > 0, "its edge");
        assert!(drawn(egui::vec2(300.0, 399.0 + h / 2.0)) > 0, "its edge");
        assert_eq!(drawn(egui::vec2(99.0 - w / 2.0, 250.0)), 0, "left of it");
        assert_eq!(drawn(egui::vec2(300.0, 401.0 + h / 2.0)), 0, "under it");
    }

    /// Two projects whose trees are mixed in the kept layout; 2 blocks 4, across from it.
    fn mixed(all: bool) -> App {
        let task = |id: u64, p: &str, state: &str| {
            format!(r#"{{"id":{id},"title":"t","state":"{state}","projects":["{p}"]}}"#)
        };
        let nodes = [
            task(1, "b", "todo"),
            task(2, "a", "todo"),
            task(3, "b", "done"),
            task(4, "a", "todo"),
        ];
        let graph = format!(
            r#"{{"all":{all},"nodes":[{}],"edges":[[2,4]]}}"#,
            nodes.join(",")
        );
        let mut app = App::blank();
        app.layout = Layout::parse(
            "view tasks 1 0 0\ncard tasks 1 0 0\ncard tasks 2 0 272\ncard tasks 4 350 340\ncard tasks 3 0 680\n",
        );
        app.apply(serde_json::from_str(&graph).unwrap());
        app
    }

    #[test]
    fn a_kept_layout_with_mixed_projects_is_grouped_when_it_opens() {
        let app = mixed(true);
        let at = places(&app);
        let below = 136 + (card::H + PROJECT_GAP) as i32;
        // `b` was first and stays first, its newer tree on top; the tree of `a` moves as a whole
        assert_eq!((at[&3], at[&1]), ((0, 0), (0, 136)), "{at:?}");
        assert_eq!((at[&2], at[&4]), ((0, below), (350, below + 68)), "{at:?}");
        let areas = app.project_areas();
        let names: Vec<&str> = areas.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(names, ["b", "a"]);
    }

    #[test]
    fn a_part_of_the_picture_moves_no_tree() {
        // the closed tasks are not there
        let kept = [(1, (0, 0)), (2, (0, 272)), (3, (0, 680)), (4, (350, 340))];
        assert_eq!(places(&mixed(false)), BTreeMap::from(kept));
        // a replay
        let mut app = mixed(false);
        let todo = app.input.nodes.iter();
        let todo = todo.filter(|t| t.state == model::State::Todo);
        let todo: Vec<u64> = todo.map(|t| t.id).collect();
        draw_only(&mut app, &todo);
        app.input.all = true;
        assert!(app.grow());
        assert_eq!(places(&app).len(), 3);
        app.group_projects(None);
        assert_eq!(places(&app)[&2], (0, 272));
        // it ends: it is the whole picture again
        app.replay = None;
        assert!(app.grow());
        assert_eq!((places(&app)[&3], places(&app)[&1]), ((0, 0), (0, 136)));
    }

    #[test]
    fn a_tree_dropped_out_of_its_order_goes_back_and_the_others_stay() {
        // 3 is the first tree of the first project, 1 the second: in another project, past the
        // whole picture, and past each other
        for (id, across) in [(3, 2000.0), (3, 200.0), (1, -500.0), (1, 2000.0)] {
            let mut app = mixed(true);
            let before = places(&app);
            app.grab_top = app.top();
            let card = app.graph.nodes_iter().find(|(_, n)| n.payload().0 == id);
            let i = card.unwrap().0;
            app.graph
                .node_mut(i)
                .unwrap()
                .set_location(egui::pos2(0.0, across));
            app.grab = Some((id, egui::Vec2::ZERO));
            app.group_projects(None);
            assert_eq!(places(&app)[&id], (0, across as i32), "in the hand");
            // the button is up in this frame
            drawn_text(|ui| app.grab_card(ui, ui.max_rect()));
            assert!(app.grab.is_none());
            assert_eq!(places(&app), before, "{id} at {across}");
        }
    }

    #[test]
    fn the_header_counts_the_sessions_of_each_phase_whatever_the_filters_say() {
        let on = |more: &str| format!(r#"{{"id":1,"tasks":[{{"id":1}}]{more}}}"#);
        let agent = |state: &str| {
            on(&format!(
                r#","agent":{{"name":"claude","state":"{state}"}}"#
            ))
        };
        let running = [
            on(r#","mode":"planning""#),
            on(r#","mode":"plan ready","grooms":[7]"#),
            agent("plan ready"),
            on(r#","mode":"implementing""#),
            agent("implementing"),
            on(r#","groomings":[{"id":1,"state":"ready","n":1}]"#),
            // its draft is groomed first, with an agent of the ui or of a terminal
            on(r#","mode":"planning","grooms":[7]"#),
            r#"{"id":1,"tasks":[],"grooms":[7],"agent":{"name":"claude","state":"planning"}}"#
                .to_string(),
            // said nothing yet, and an agent that is gone
            on(""),
            agent("failed"),
            // the ui started again: the tasks say it
            r#"{"id":1,"tasks":[{"id":1,"status":"working"}]}"#.to_string(),
        ];
        let json = format!(
            r#"{{"nodes":[],"sessions":[{}],"planned":[{}],"history":[{}]}}"#,
            running.join(","),
            on(r#","ended":5,"block":"planned","saved":{}"#),
            on(r#","ended":5,"mode":"implementing""#),
        );
        let mut app = app(&json);
        let count = |app: &App| model::Phase::ALL.map(|p| p.count(&app.input));
        assert_eq!(count(&app), [3, 3, 1, 3]);
        app.session_text.query = "nothing".into();
        let mut rect = egui::Rect::NOTHING;
        let text = drawn_text(|ui| rect = counters_ui(ui, &app.input).rect);
        assert_eq!(text, "3\n3\n1\n3\n");
        // in one row
        assert!(rect.width() > 1.5 * rect.height(), "{rect}");
        // they stand under the logo, above the rest
        assert!(drawn_text(|ui| app.panel(ui)).starts_with("3\n3\n1\n3\n"));
    }

    #[test]
    fn the_version_says_how_far_its_update_is() {
        let row = |state: &str, note: &str| {
            let json = format!(
                r#"{{"now":"0.3.0-dev (b22cc37)","stable":false,"state":"{state}","note":"{note}"}}"#
            );
            let v: model::Version = serde_json::from_str(&json).unwrap();
            let text = drawn_text(|ui| {
                version_ui(ui, &v);
                notes_ui(ui, &v, &model::Account::default());
            });
            assert!(text.contains("0.3.0-dev (b22cc37)"), "{text}");
            text
        };
        assert!(row("rest", "").contains("check for updates"));
        assert!(!row("checking", "").contains("check for updates"));
        let latest = row("latest", "");
        assert!(latest.contains("the latest") && latest.contains("check for updates"));
        assert!(row("newer", "dev (abc1234)").contains("update to dev (abc1234)"));
        assert!(row("updating", "Compiling egui").contains("Compiling egui"));
        let installed = row("installed", "dev/tf");
        assert!(installed.contains("restart now") && installed.contains("dev/tf"));
        let failed = row("failed", "no answer");
        assert!(failed.contains("no answer") && failed.contains("check for updates"));
        // each link sends its click
        for (state, text, what) in [
            ("rest", "check for updates", "check"),
            ("newer", "update to 0.4.0", "update"),
            ("installed", "restart now", "restart"),
        ] {
            let v = format!(r#"{{"now":"0.3.0","state":"{state}","note":"0.4.0"}}"#);
            let v: model::Version = serde_json::from_str(&v).unwrap();
            take_update();
            click_text(text, |ui| version_ui(ui, &v));
            assert_eq!(take_update(), Some(what));
        }
        // the time of its commit, in UTC and as an age
        let v = r#"{"now":"0.3.0 (b22cc37)","at":60,"stable":true,"state":"rest"}"#;
        let v: model::Version = serde_json::from_str(v).unwrap();
        let text = drawn_text(|ui| version_ui(ui, &v));
        assert!(text.contains("1970-01-01 00:01 UTC · "), "{text}");
        assert!(text.contains("d ago"), "{text}");
        // a server that does not say its version has no row
        let none = drawn_text(|ui| version_ui(ui, &model::Version::default()));
        assert_eq!(none, "");
    }

    #[test]
    fn a_notification_opens_its_session_a_failed_one_too() {
        let mut app = app(TWO);
        let one = r#"{"id":1,"tasks":[{"id":1}]}"#;
        app.input.sessions = vec![serde_json::from_str(one).unwrap()];
        let failed = r#"{"id":2,"ended":5,"left":[],"tasks":[{"id":2}]}"#;
        app.input.history = vec![serde_json::from_str(failed).unwrap()];
        for (now, id) in [(1.0, 1), (2.0, 2)] {
            send(Msg::Open(id));
            app.take_messages();
            app.focus_played(now);
            assert_eq!((app.session_focus, app.open_session), (Some(id), None));
        }
        // one that is gone changes nothing, now or later
        send(Msg::Open(9));
        app.take_messages();
        app.focus_played(3.0);
        assert_eq!((app.session_focus, app.open_session), (Some(2), None));
    }

    #[test]
    fn the_notifications_are_turned_on_by_a_click_until_they_are_on() {
        let drawn = |state: &str| {
            set_notify(state);
            drawn_text(notify_ui)
        };
        assert_eq!(
            (drawn("granted"), drawn("")),
            (String::new(), String::new())
        );
        assert!(drawn("denied").contains("blocked in the browser"));
        assert!(drawn("default").contains("turn on") && !take_notify());
        click_all(&["notifications: turn on"], notify_ui);
        assert!(take_notify() && !take_notify());
        set_notify("");
    }

    #[test]
    fn a_click_on_a_node_moves_nothing_and_a_drag_heats_the_areas_up() {
        let ctx = egui::Context::default();
        let mut app = filtered_page(&ctx);
        app.set_view(View::Areas);
        frame(&mut app, &ctx, vec![]);
        while !app.sim.as_ref().is_some_and(areas::Sim::at_rest) {
            frame(&mut app, &ctx, vec![]);
        }
        let i = app.graph.nodes_iter().next().unwrap().0;
        let at = app.graph.node(i).unwrap().location();
        let hold = |app: &mut App, to: egui::Pos2| {
            let n = app.graph.node_mut(i).unwrap();
            n.set_dragged(true);
            n.set_location(to);
            app.step_areas(&ctx);
            app.sim.as_ref().unwrap().at_rest()
        };
        let was = places(&app);
        assert!(hold(&mut app, at) && places(&app) == was);
        assert!(!hold(&mut app, at + egui::vec2(30.0, 0.0)));
    }

    #[test]
    fn a_page_shows_what_another_one_showed() {
        let mut one = app(TWO);
        one.open_filters(now_secs());
        one.set_view(View::Areas);
        one.levels
            .focus(BTreeSet::from([2]), None, &one.input)
            .unwrap();
        one.filters.chips.bug = true;
        let json = serde_json::to_string(&one.seen()).unwrap();
        // it comes before the graph, as the page opens
        let mut other = App::blank();
        INBOX.with(|i| i.borrow_mut().clear());
        send(Msg::Seen(serde_json::from_str(&json).unwrap()));
        send(Msg::Graph(serde_json::from_str(TWO).unwrap()));
        other.take_messages();
        assert_eq!(other.seen(), one.seen());
        assert_eq!(other.levels.data(), one.levels.data());
        assert!(other.view == View::Areas && other.look.is_some() && other.filters.chips.bug);
        // the next graph leaves the page to its owner
        other.levels.base();
        other.apply(serde_json::from_str(TWO).unwrap());
        assert!(other.to_show.is_none() && other.levels.top().is_none());
    }

    #[test]
    fn a_stop_beside_work_is_asked_once_more() {
        let said = |texts: &[&str]| {
            let _ = take_stop();
            click_all(texts, stop_ui);
            take_stop()
        };
        assert_eq!(said(&["stop the server"]), Some("stop"));
        // the server answered that something still works
        set_work("* the login (dev/a)\n* 2 plans in a queue\n");
        // the window has its size after a frame
        let drawn = click_all(&["still working"], stop_ui);
        let text: String = drawn.into_iter().map(|(t, _)| t).collect();
        assert!(text.contains("the login (dev/a)") && text.contains("2 plans in a queue"));
        assert_eq!(said(&["keep it running"]), None);
        assert!(!drawn_text(stop_ui).contains("still working"));
        set_work("* the login (dev/a)\n");
        assert_eq!(said(&["stop all the same"]), Some("stop yes"));
        assert!(!drawn_text(stop_ui).contains("still working"));
    }

    #[test]
    fn the_account_is_shown_and_a_logout_beside_sessions_is_asked_once_more() {
        let input = |account: &str, sessions: &str| -> Input {
            let json = format!(r#"{{"nodes":[],"account":{{{account}}},"sessions":[{sessions}]}}"#);
            serde_json::from_str(&json).unwrap()
        };
        let on = r#""state":"in","email":"a@b.c","plan":"max""#;
        let runs = r#"{"id":1,"claude":"x","tasks":[]}"#;
        let said = |input: &Input, texts: &[&str]| {
            let _ = take_account();
            click_all(texts, |ui| account_ui(ui, input));
            take_account()
        };
        let drawn = |input: &Input| {
            drawn_text(|ui| {
                account_ui(ui, input);
                notes_ui(ui, &model::Version::default(), &input.account);
            })
        };
        // nothing is known, nothing is drawn
        assert_eq!(drawn(&input("", "")), " \n");
        let quiet = input(on, "");
        assert!(drawn(&quiet).contains("claude: a@b.c · max"));
        assert_eq!(said(&quiet, &["log out"]), Some("logout"));
        // with a session that runs it needs a second click, and can be taken back
        let busy = input(on, runs);
        assert_eq!(said(&busy, &["log out"]), None);
        assert_eq!(
            said(&busy, &["log out", "log out all the same"]),
            Some("logout")
        );
        assert_eq!(said(&busy, &["log out", "stay logged in"]), None);
        let left = click_all(&["log out"], |ui| account_ui(ui, &busy));
        assert!(
            left.iter()
                .any(|(t, _)| t.contains("1 session runs now and may fail")),
            "{left:?}"
        );
        // logged out, and the way of a login
        let out = input(r#""state":"out","note":"the login ended""#, "");
        assert!(drawn(&out).contains("not logged in") && drawn(&out).contains("the login ended"));
        assert_eq!(said(&out, &["log in"]), Some("login"));
        let waits = input(
            r#""state":"out","doing":"login","url":"https://claude.example/x""#,
            "",
        );
        assert!(
            drawn(&waits).contains("waiting for the browser")
                && drawn(&waits).contains("open the login page")
        );
        assert_eq!(said(&waits, &["cancel"]), Some("cancel"));
        // what is no address is no link
        let odd = input(r#""state":"out","doing":"login","url":"javascript:1""#, "");
        assert!(!drawn(&odd).contains("open the login page"));
    }

    #[test]
    fn the_theme_of_the_stored_layout_is_the_one_of_the_page_and_a_switch_is_sent() {
        let mut app = App::blank();
        INBOX.with(|i| i.borrow_mut().clear());
        send(Msg::Layout("theme light\n".into()));
        app.take_messages();
        assert_eq!(app.layout.theme, Some(egui::Theme::Light));
        let text = drawn_text(|ui| {
            theme::register(ui.ctx());
            theme::follow(ui, app.layout.theme.unwrap());
            assert_eq!(ui.ctx().theme(), egui::Theme::Light);
            assert!(!ui.visuals().dark_mode);
            assert_eq!(ui.visuals().panel_fill, colors().panel);
            app.theme_ui(ui);
        });
        // a symbol and no word
        assert_eq!(text, "");
        take_layout(true);
        let ctx = egui::Context::default();
        let mut show = |events: Vec<egui::Event>| {
            let mut at = egui::Pos2::ZERO;
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                theme::register(ui.ctx());
                theme::follow(ui, app.layout.theme.unwrap());
                at = app.theme_ui(ui).rect.center();
            });
            out.textures_delta.clear();
            at
        };
        let pos = show(Vec::new());
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        show(vec![egui::Event::PointerMoved(pos), button(true)]);
        show(vec![button(false)]);
        assert_eq!(app.layout.theme, Some(egui::Theme::Dark));
        assert_eq!(take_layout(true).as_deref(), Some("theme dark\n"));
    }

    #[test]
    fn the_stored_layout_places_the_cards_of_the_first_graph() {
        let mut app = App::blank();
        INBOX.with(|i| i.borrow_mut().clear());
        send(Msg::Layout(
            "view tasks 0.5 30 40\ncard tasks 1 -100 50\ncard tasks 2 900 50\n".into(),
        ));
        send(Msg::Graph(serde_json::from_str(TWO).unwrap()));
        app.take_messages();
        assert!(!app.auto && app.restore_frame);
        assert_eq!(app.fit_once, 0, "the tab has a zoom of its own");
        assert_eq!(
            places(&app),
            BTreeMap::from([(1, (-100, 50)), (2, (900, 50))])
        );
        // `r`: the owner asks for the layout again, with its fit
        app.reset_layout(true);
        assert!(app.auto && app.fit_once > 0);
        assert!(app.layout.of(View::Tasks).at.is_empty());
        let sent = take_layout(true).unwrap();
        assert!(sent.starts_with("reset tasks\n"), "{sent}");
    }

    #[test]
    fn the_picture_stays_on_the_screen_when_a_bar_moves_the_canvas() {
        let mut app = app(TWO);
        app.layout =
            Layout::parse("view tasks 0.5 300 40\ncard tasks 1 400 0\ncard tasks 2 800 0\n");
        take_layout(true);
        egui::__run_test_ui(|ui| {
            // the left bar is open: the canvas starts 200 points from the corner of the page
            let open = egui::pos2(200.0, 8.0);
            app.hold_picture(ui, open);
            app.put_frame(ui, open);
            let meta = MetadataFrame::new(None).load(ui);
            assert_eq!((meta.zoom, meta.pan), (0.5, egui::vec2(100.0, 32.0)));
            app.keep_layout(ui, open);
            assert_eq!(take_layout(true), None, "nothing changed");
            // the bar closes: the canvas moves 200 to the left. The library adds that move to the
            // pan when it draws, and with it the zero of the canvas is where it was on the page
            let closed = egui::pos2(0.0, 8.0);
            app.hold_picture(ui, closed);
            let mut meta = MetadataFrame::new(None).load(ui);
            assert_eq!(meta.pan, egui::vec2(500.0, 32.0));
            meta.pan += closed - open;
            meta.save(ui);
            app.keep_layout(ui, closed);
            assert_eq!(
                take_layout(true),
                None,
                "the kept pan is counted from the page"
            );
        });
    }

    #[test]
    fn the_areas_start_at_rest_where_the_owner_left_them() {
        let mut app = App::blank();
        app.view = View::Areas;
        app.layout = Layout::parse("view areas 1 0 0\ncard areas 1 10 20\ncard areas 2 500 20\n");
        app.apply(serde_json::from_str(TWO).unwrap());
        let sim = app
            .sim
            .as_ref()
            .expect("the force layout is made with the graph");
        assert!(sim.at_rest());
        let at: BTreeMap<u64, (f32, f32)> = sim.bodies.iter().map(|b| (b.id, b.pos)).collect();
        assert_eq!(at, BTreeMap::from([(1, (10.0, 20.0)), (2, (500.0, 20.0))]));
        // a card that comes back to its place heats nothing up; a new one does
        draw_only(&mut app, &[1]);
        assert!(app.grow());
        assert_eq!(app.graph.nodes_iter().count(), 1);
        app.replay = None;
        assert!(app.grow());
        assert!(app.sim.as_ref().unwrap().at_rest());
        let more = TWO.replace("}],", r#"},{"id":3,"title":"c","state":"todo"}],"#);
        app.apply(serde_json::from_str(&more).unwrap());
        assert!(!app.sim.as_ref().unwrap().at_rest());
    }
}
