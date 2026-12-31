//! The data the page draws: tasks and links as the cli gives them, the highlighted ids, and the
//! graph of `egui_graphs` built from them. No rule of tf is decided here: the cli computes the
//! graph and the cone, this only draws what it is given.

use crate::card::Card;
use crate::theme;
use crate::wire::NoEdge;
use eframe::egui::Color32;
use egui_graphs::Graph;
use petgraph::{
    stable_graph::{DefaultIx, NodeIndex},
    Directed,
};
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// The status of a task as the cli names it: how far it is. What it is, is its type (`Kind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Draft,
    Todo,
    Done,
    Rip,
    Backlog,
    /// An open task a running session holds: a state of the ui only, never in `tf.md`.
    InProgress,
    /// A task an agent proposes in plan mode: a state of the ui only, never in `tf.md`.
    Planning,
    /// An open task of a saved plan, ready to implement: a state of the ui only, never in `tf.md`.
    Planned,
}

impl State {
    pub fn name(self) -> &'static str {
        match self {
            State::Draft => "draft",
            State::Todo => "todo",
            State::Done => "done",
            State::Rip => "rip",
            State::Backlog => "backlog",
            State::InProgress => "in progress",
            State::Planning => "planning",
            State::Planned => "planned",
        }
    }

    pub fn color(self) -> Color32 {
        let c = theme::colors();
        match self {
            State::Draft => c.lime,
            State::Todo => c.blue,
            State::Done => c.green,
            State::Rip => c.rip,
            State::Backlog => c.violet,
            State::InProgress => c.magenta,
            State::Planning => c.sky,
            State::Planned => c.pink,
        }
    }
}

/// The type of a task as the cli names it. It stays the same whatever the status is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// A plain task: the ui leaves it out, and no mark says it.
    #[default]
    Task,
    Bug,
    Question,
    Job,
}

impl Kind {
    pub const ALL: [Kind; 4] = [Kind::Task, Kind::Bug, Kind::Question, Kind::Job];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Task => "task",
            Kind::Bug => "bug",
            Kind::Question => "question",
            Kind::Job => "job",
        }
    }

    /// The colour of its mark; None for a plain task, which has none.
    pub fn color(self) -> Option<Color32> {
        let c = theme::colors();
        match self {
            Kind::Task => None,
            Kind::Bug => Some(c.red),
            Kind::Question => Some(c.question),
            Kind::Job => Some(c.teal),
        }
    }

    /// The type a mark of the id line of a card names (`label`), if it names one.
    pub fn of_mark(mark: &str) -> Option<Kind> {
        [Kind::Bug, Kind::Question, Kind::Job]
            .into_iter()
            .find(|k| k.name() == mark)
    }
}

/// How much the owner wants a task. A task may have none set: it counts as medium, and no mark says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Priority {
    High,
    Medium,
    Low,
}

impl Priority {
    /// The most wanted first.
    pub const ALL: [Priority; 3] = [Priority::High, Priority::Medium, Priority::Low];

    pub fn name(self) -> &'static str {
        match self {
            Priority::High => "high",
            Priority::Medium => "medium",
            Priority::Low => "low",
        }
    }

    pub fn color(self) -> Color32 {
        let c = theme::colors();
        match self {
            Priority::High => c.red,
            Priority::Medium => c.orange,
            Priority::Low => c.grey,
        }
    }

    /// The priority a word of the last line of a card names (`label`): `+high`, as its chip in
    /// `tf.md`, which no tag can be.
    pub fn of_mark(mark: &str) -> Option<Priority> {
        let name = mark.strip_prefix('+')?;
        Priority::ALL.into_iter().find(|p| p.name() == name)
    }
}

/// How dangerous an option of a question is, as the agent marks it in front of its label.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Danger {
    /// It changes what others share: a merge into the default branch.
    Warning,
    /// It changes what runs: a deploy.
    Danger,
}

impl Danger {
    pub fn name(self) -> &'static str {
        match self {
            Danger::Warning => "warning",
            Danger::Danger => "danger",
        }
    }

    pub fn color(self) -> Color32 {
        match self {
            Danger::Warning => theme::colors().warn,
            Danger::Danger => theme::colors().fail,
        }
    }

    /// The mark in front of `label`, if it has one, and the rest of the label.
    pub fn of(label: &str) -> (Option<Danger>, &str) {
        for danger in [Danger::Warning, Danger::Danger] {
            let mark = format!("[{}]", danger.name());
            if let Some(rest) = label.trim_start().strip_prefix(&mark) {
                return (Some(danger), rest.trim_start());
            }
        }
        (None, label)
    }
}

/// The status of a task of a session, as the agent reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    #[default]
    Pending,
    Working,
    Blocked,
    Done,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SessionTask {
    pub id: u64,
    #[serde(default)]
    pub status: Status,
}

/// How far the grooming of a task is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GroomState {
    Runs,
    /// The result waits for the owner.
    Ready,
    /// It was accepted, and is written now.
    Writing,
    Failed,
}

/// The grooming of a task by a model with no agent (`Session::groomings`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Grooming {
    /// The task.
    pub id: u64,
    pub state: GroomState,
    /// The number of the result: what was typed into another one is not for this one.
    pub n: u64,
    /// The task is in the backlog: the owner says where it goes.
    #[serde(default)]
    pub backlog: bool,
    /// The task is open already, and is groomed again.
    #[serde(default)]
    pub todo: bool,
    /// The id of the model the owner picked for it; empty for the one of the hook.
    #[serde(default)]
    pub model: String,
    /// Where the model says it goes: `keep`, `todo` or `rip`; empty for a draft.
    #[serde(default)]
    pub verdict: String,
    #[serde(default)]
    pub why: String,
    /// The type the model says fits the task, when it has another.
    #[serde(default)]
    pub fits: Option<Kind>,
    /// What went wrong, with the model or with the writing.
    #[serde(default)]
    pub failed: String,
}

/// The next step of a session, which is the owner's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Next {
    /// A result of its grooming waits.
    Groom,
    /// It rests, and its open tasks are planned next.
    Plan,
    /// Its plan waits for the approval.
    Approve,
    /// Its saved plan waits for the start.
    Start,
    /// It asks how it ends.
    Finalize,
}

/// Where a session that ended stands in the bar, in the word of the ui. The order is the one of the bar.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Block {
    /// The last stage it completed.
    Implemented,
    Planned,
    Groomed,
    /// It completed none, and has an open task.
    Stopped,
    /// It finalized, or its tasks went on in a later session: it has no next step.
    #[default]
    History,
}

impl Block {
    pub const ALL: [Block; 5] = [
        Block::Implemented,
        Block::Planned,
        Block::Groomed,
        Block::Stopped,
        Block::History,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Block::Implemented => "implemented",
            Block::Planned => "planned",
            Block::Groomed => "groomed",
            Block::Stopped => "stopped",
            Block::History => "history",
        }
    }
}

/// What a click on `add to plan` does to a session, in the word of the ui.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Adds {
    /// Its agent plans, and has to think again: the owner confirms it first.
    Warn,
    /// Its plan is ready or saved, and is made again.
    Now,
    /// It grooms the tasks too.
    Groom,
}

/// A session of an agent: the tasks of its plan in order, and the unix time of its last update.
#[derive(Debug, Clone, Deserialize)]
pub struct Session {
    pub id: u64,
    /// Where it stands once it ended.
    #[serde(default)]
    pub block: Block,
    /// The project the agent works in: the home folder of its `.tf`, relative to `~`.
    #[serde(default)]
    pub root: String,
    /// What the session is about, in one line and in a few: the words of its session hook `title`;
    /// empty before the first ones.
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub at: u64,
    /// The unix time the session ended or was dropped; None while it runs.
    #[serde(default)]
    pub ended: Option<u64>,
    /// The agent the ui started for it in the background, when it did.
    #[serde(default)]
    pub agent: Option<Started>,
    /// The page may end it: the ui says so for a session of an agent it started whose plan
    /// waits, or whose process ended and that nobody resumed.
    #[serde(default)]
    pub ends: bool,
    /// The owner chose how it ends, and the agent does that now.
    #[serde(default)]
    pub finalizing: bool,
    /// The Claude Code session the agent works in (a UUID); empty when the ui does not know it.
    #[serde(default)]
    pub claude: String,
    /// The shell line that resumes that session in a terminal; empty with no `claude`.
    #[serde(default)]
    pub resume: String,
    /// How far its plan is, as the hooks of Claude Code say; None for a session they said nothing
    /// of.
    #[serde(default)]
    pub mode: Option<Mode>,
    /// The tasks it grooms, with no agent: what it makes of each is a rework in its plan.
    #[serde(default)]
    pub groomings: Vec<Grooming>,
    /// What the owner does next with it, in the word of the ui; None while it waits for nothing.
    #[serde(default)]
    pub next: Option<Next>,
    /// Whether the owner may add tasks to what it plans or grooms; None when not.
    #[serde(default)]
    pub adds: Option<Adds>,
    /// The drafts among its tasks that are groomed now, as the first step of its planning.
    #[serde(default)]
    pub grooms: Vec<u64>,
    /// The plan waits for the owner: the page may approve it.
    #[serde(default)]
    pub approve: bool,
    /// The owner saved its plan, or the agent that implemented it failed, and it waits for its start.
    #[serde(default)]
    pub saved: Option<SavedPlan>,
    /// The place of its saved plan in the queue of its project; None when it is in none.
    #[serde(default)]
    pub queued: Option<Queued>,
    /// That queue takes no more plans.
    #[serde(default)]
    pub full: bool,
    /// Why its plan may not be queued, whatever room there is: its end does not merge. Empty when it may.
    #[serde(default)]
    pub unfit: String,
    /// The place its plan would get in that queue, from 1; 0 when the server sent none.
    #[serde(default)]
    pub turn: usize,
    /// Its agent failed and it still has its tasks: what is in each repository of the work, a line for each. The
    /// note of the agent says why. None for a session that did not fail.
    #[serde(default)]
    pub left: Option<Vec<String>>,
    /// Why the start with another model did not go on after its plan was saved; mostly empty.
    #[serde(default)]
    pub refused: String,
    /// The name of the model of the terminal that works it; empty for an agent of the ui, which has its own.
    #[serde(default)]
    pub model: String,
    /// The model recommended for the implementation of its plan.
    #[serde(default)]
    pub advice: Option<Advice>,
    /// That model is looked for now.
    #[serde(default)]
    pub looks: bool,
    /// Why its plan must not be implemented now, beside the implementations that run; empty when
    /// it may.
    #[serde(default)]
    pub held: String,
    /// The text of the plan (markdown), once it is ready.
    #[serde(default)]
    pub plan: String,
    /// The short hashes of the commits of its tasks, each once.
    #[serde(default)]
    pub commits: Vec<String>,
    /// What it used while it planned and while it implemented, a row for each model; None when the
    /// ui does not know.
    #[serde(default)]
    pub stats: Option<[Vec<Row>; 2]>,
    /// What the calls of the service model for it used, a row for each model; it is in no other sum.
    #[serde(default)]
    pub service: Vec<Row>,
    /// The skills it used, the dearest first; empty when none was.
    #[serde(default)]
    pub skills: Vec<Skill>,
    /// Its questions to the index of the code (`tf code`), for each command: how many, their seconds, and the
    /// characters of their output.
    #[serde(default)]
    pub code: Vec<(String, u64, u64, u64)>,
    /// How many entries its log has: the page asks for the log of the session it shows when this
    /// changes.
    #[serde(default)]
    pub log: usize,
    /// An agent in the background may go on with its conversation.
    #[serde(default)]
    pub takes: bool,
    /// Why none may.
    #[serde(default)]
    pub busy: String,
    /// It ended, and the owner may go on talking in its conversation.
    #[serde(default)]
    pub talks: bool,
    /// Why they may not.
    #[serde(default)]
    pub mute: String,
    /// Its agent answers them now.
    #[serde(default)]
    pub answers: bool,
    /// Why the last message has no answer.
    #[serde(default)]
    pub unanswered: String,
    /// How long its conversation is, in tokens: what goes on with it reads all of them. 0 when it is not
    /// known.
    #[serde(default)]
    pub size: u64,
    /// What its session hooks said last.
    #[serde(default)]
    pub hooks: Vec<HookText>,
    /// How far it is; None for one of a version that kept no stages.
    #[serde(default)]
    pub progress: Option<Progress>,
    pub tasks: Vec<SessionTask>,
}

/// The name of a session: its title; before the hook `title` spoke the title of its only task, or how many
/// tasks it has.
pub fn session_name(input: &Input, s: &Session) -> String {
    if !s.title.is_empty() {
        return s.title.clone();
    }
    match s.tasks.as_slice() {
        [] => "no task yet".into(),
        [one] => {
            let task = input.nodes.iter().find(|t| t.id == one.id);
            task.map_or("1 task".into(), |t| t.title.clone())
        }
        all => format!("{} tasks", all.len()),
    }
}

/// The place of a saved plan in the queue of its project: it starts by itself in its turn.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct Queued {
    /// From 1, and how many there are.
    pub at: usize,
    pub of: usize,
    /// What the queue waits for; empty for one that waits for the plans before it only.
    #[serde(default)]
    pub waits: String,
    /// It goes on in its conversation; else a fresh agent has it.
    #[serde(default)]
    pub on: bool,
    /// The name of the model.
    #[serde(default)]
    pub model: String,
}

/// How far a stage or a step is, in the word of the ui.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum How {
    Done,
    Now,
    /// It is the turn of the owner.
    Waits,
    #[default]
    Todo,
    /// The work went on without it.
    Skipped,
    Failed,
}

/// A session that was in a stage with a task: its id, when it began and when it ended (unix times, 0 while it goes
/// on).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
pub struct Visit(pub u64, pub u64, pub u64);

/// A stage of a session: how far it is, when it began and ended (unix times, 0 for not yet) and the
/// seconds its service calls took.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(from = "(How, u64, u64, u64)")]
pub struct StageAt {
    pub look: How,
    pub at: u64,
    pub end: u64,
    pub secs: u64,
}

impl From<(How, u64, u64, u64)> for StageAt {
    fn from((look, at, end, secs): (How, u64, u64, u64)) -> StageAt {
        StageAt {
            look,
            at,
            end,
            secs,
        }
    }
}

/// A step of the approved plan, or a task of a plan that names no steps.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Step {
    pub text: String,
    pub tasks: Vec<u64>,
    pub state: How,
}

/// How far a session is: its stages (`progress::STAGES`) and its steps.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct Progress {
    pub stages: Vec<StageAt>,
    pub steps: Vec<Step>,
}

/// The last word of a session hook: a small agent call the ui makes at the points of a session.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct HookText {
    pub name: String,
    /// The unix time of its last call.
    #[serde(default)]
    pub at: u64,
    #[serde(default)]
    pub text: String,
    /// Why the last call gave no answer; empty when it did.
    #[serde(default)]
    pub failed: String,
}

/// What a session used, or one model in it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Used {
    /// The seconds the agent worked.
    pub secs: u64,
    /// The tokens: the new input, the input from the cache and the output.
    pub fresh: u64,
    pub cached: u64,
    pub out: u64,
    /// The cost in micro-dollars, without the `unpriced` answers: no price is known for their model.
    pub cost: u64,
    pub unpriced: u64,
}

impl Used {
    pub fn plus(self, o: Used) -> Used {
        Used {
            secs: self.secs + o.secs,
            fresh: self.fresh + o.fresh,
            cached: self.cached + o.cached,
            out: self.out + o.out,
            cost: self.cost + o.cost,
            unpriced: self.unpriced + o.unpriced,
        }
    }

    pub fn tokens(self) -> u64 {
        self.fresh + self.cached + self.out
    }
}

/// What a model used, as the ui sends it: its short name (empty when it is not known) and the
/// numbers of `Used` in their order.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(from = "(String, u64, u64, u64, u64, u64, u64)")]
pub struct Row {
    pub model: String,
    pub used: Used,
}

impl From<(String, u64, u64, u64, u64, u64, u64)> for Row {
    fn from(row: (String, u64, u64, u64, u64, u64, u64)) -> Row {
        let (model, secs, fresh, cached, out, cost, unpriced) = row;
        let used = Used {
            secs,
            fresh,
            cached,
            out,
            cost,
            unpriced,
        };
        Row { model, used }
    }
}

/// What was done while a skill was the one that was loaded last, as the ui sends it: its name (empty for
/// the answers of no skill), the numbers of `Used`, how often it was used, and whether it is a custom one.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(from = "(String, u64, u64, u64, u64, u64, u64, u64, bool)")]
pub struct Skill {
    pub name: String,
    pub used: Used,
    pub uses: u64,
    pub custom: bool,
}

impl From<(String, u64, u64, u64, u64, u64, u64, u64, bool)> for Skill {
    fn from(row: (String, u64, u64, u64, u64, u64, u64, u64, bool)) -> Skill {
        let (name, secs, fresh, cached, out, cost, unpriced, uses, custom) = row;
        let used = Row::from((String::new(), secs, fresh, cached, out, cost, unpriced)).used;
        Skill {
            name,
            used,
            uses,
            custom,
        }
    }
}

/// The sum of the rows.
pub fn sum<'a>(rows: impl IntoIterator<Item = &'a Row>) -> Used {
    rows.into_iter()
        .fold(Used::default(), |all, r| all.plus(r.used))
}

/// The rows as one list with one row for each model, by its name.
pub fn by_model(rows: &[&[Row]]) -> Vec<Row> {
    let mut all: BTreeMap<&str, Used> = BTreeMap::new();
    for r in rows.iter().copied().flatten() {
        let used = all.entry(&r.model).or_default();
        *used = used.plus(r.used);
    }
    let row = |(model, used): (&str, Used)| Row {
        model: model.to_string(),
        used,
    };
    all.into_iter().map(row).collect()
}

/// The cost a session added: `+$0.04`, `+$4.12`, `+$128`. A `?` says that there is more, of a model
/// with no known price.
pub fn short_cost(u: Used) -> String {
    let more = if u.unpriced > 0 { "?" } else { "" };
    let cents = (u.cost + 5_000) / 10_000;
    match u.cost {
        0 if u.unpriced > 0 => more.to_string(),
        1..=9_999 => format!("<$0.01{more}"),
        _ if cents >= 10_000 => format!("+${}{more}", (u.cost + 500_000) / 1_000_000),
        _ => format!("+${}.{:02}{more}", cents / 100, cents % 100),
    }
}

/// A number of tokens in three digits or so: `950`, `12.3k`, `1.9M`.
pub fn short_count(n: u64) -> String {
    match n {
        0..=999 => n.to_string(),
        1_000..=999_949 => format!("{:.1}k", n as f64 / 1e3),
        _ => format!("{:.1}M", n as f64 / 1e6),
    }
}

/// A time of work: `45s`, `12m`, `1h 05m`.
pub fn short_time(secs: u64) -> String {
    match secs {
        0..=59 => format!("{secs}s"),
        60..=3599 => format!("{}m", secs / 60),
        _ => format!("{}h {:02}m", secs / 3600, secs / 60 % 60),
    }
}

/// What the ui says of a saved plan.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct SavedPlan {
    /// The tasks that were changed since it was saved: with one of them the plan is outdated.
    #[serde(default)]
    pub changed: Vec<u64>,
}

/// How far the plan of a Claude Code session is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum Mode {
    #[serde(rename = "planning")]
    Planning,
    #[serde(rename = "plan ready")]
    Ready,
    #[serde(rename = "implementing")]
    Implementing,
}

impl Mode {
    pub fn name(self) -> &'static str {
        match self {
            Mode::Planning => "plan mode · planning",
            Mode::Ready => "plan mode · plan ready",
            Mode::Implementing => "implementing",
        }
    }

    pub fn color(self) -> Color32 {
        match self {
            Mode::Planning => theme::colors().blue,
            Mode::Ready => theme::colors().green,
            Mode::Implementing => theme::colors().magenta,
        }
    }
}

/// What a session is at now, whoever says it: its Claude Code, the agent of the ui, or its tasks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Grooming,
    Planning,
    Planned,
    Implementing,
}

impl Phase {
    pub const ALL: [Phase; 4] = [
        Phase::Grooming,
        Phase::Planning,
        Phase::Planned,
        Phase::Implementing,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Phase::Grooming => "grooming",
            Phase::Planning => "planning",
            Phase::Planned => "planned",
            Phase::Implementing => "implementing",
        }
    }

    pub fn color(self) -> Color32 {
        match self {
            Phase::Grooming => theme::colors().teal,
            Phase::Planning => Mode::Planning.color(),
            Phase::Planned => State::Planned.color(),
            Phase::Implementing => Mode::Implementing.color(),
        }
    }

    /// How many sessions are in this phase, of every project.
    pub fn count(self, input: &Input) -> usize {
        let all = input.sessions.iter().chain(&input.planned);
        all.filter(|s| Phase::of(s) == Some(self)).count()
    }

    /// The phase of `s`: a plan that waits for the owner is still planning. None for a session that
    /// ended, and for one that has said nothing yet.
    pub fn of(s: &Session) -> Option<Phase> {
        if s.saved.is_some() {
            return Some(Phase::Planned);
        }
        if s.ended.is_some() {
            return None;
        }
        if !s.groomings.is_empty() {
            return Some(Phase::Grooming);
        }
        // the drafts of a planning are groomed first, while its agent starts
        let planning = match s.grooms.is_empty() {
            true => Phase::Planning,
            false => Phase::Grooming,
        };
        let agent = s.agent.as_ref().map(|a| a.state);
        match (agent.filter(|a| *a != AgentState::Resumed), s.mode) {
            (Some(AgentState::Planning), _) => Some(planning),
            (Some(AgentState::Ready), _) => Some(Phase::Planning),
            (Some(AgentState::Implementing), _) => Some(Phase::Implementing),
            (Some(_), _) => None,
            (_, Some(Mode::Planning)) => Some(planning),
            (_, Some(Mode::Ready)) => Some(Phase::Planning),
            (_, Some(Mode::Implementing)) => Some(Phase::Implementing),
            // the ui started again and the agent has not spoken since
            _ => {
                let begun = s.finalizing || s.tasks.iter().any(|t| t.status != Status::Pending);
                begun.then_some(Phase::Implementing)
            }
        }
    }
}

/// The first id that names no task (`plan::TRANSIENT` of the cli): the cards of a plan.
pub const TRANSIENT: u64 = 1 << 52;

/// Whether `id` names what only the ui knows, and no task.
pub fn transient(id: u64) -> bool {
    id >= TRANSIENT
}

/// How far an agent the ui started is. While its process runs: it plans, its plan waits for the
/// owner, it implements. Then it is done, or stopped with no approved plan, or it failed; it is
/// resumed once the owner opened its session in a terminal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum AgentState {
    #[serde(rename = "planning")]
    Planning,
    #[serde(rename = "plan ready")]
    Ready,
    #[serde(rename = "implementing")]
    Implementing,
    #[serde(rename = "done")]
    Done,
    #[serde(rename = "stopped")]
    Stopped,
    #[serde(rename = "resumed")]
    Resumed,
    #[serde(rename = "failed")]
    Failed,
}

impl AgentState {
    pub fn name(self) -> &'static str {
        match self {
            AgentState::Planning => "planning",
            AgentState::Ready => "plan ready",
            AgentState::Implementing => "implementing",
            AgentState::Done => "done",
            AgentState::Stopped => "stopped",
            AgentState::Resumed => "resumed",
            AgentState::Failed => "failed",
        }
    }

    pub fn color(self) -> Color32 {
        match self {
            AgentState::Planning => theme::colors().blue,
            AgentState::Ready => theme::colors().green,
            AgentState::Implementing => theme::colors().magenta,
            AgentState::Done | AgentState::Resumed => theme::colors().muted,
            AgentState::Stopped => theme::colors().orange,
            AgentState::Failed => theme::colors().warn,
        }
    }

    /// Whether its process runs: it has no terminal, the page is the only place to answer it.
    pub fn runs(self) -> bool {
        matches!(
            self,
            AgentState::Planning | AgentState::Ready | AgentState::Implementing
        )
    }
}

/// An agent the ui started in the background for a play: its name, how far it is, the file its
/// output went to and, for a failed one, what went wrong.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Started {
    pub name: String,
    pub state: AgentState,
    /// The name of the model it runs with; empty for a run of before.
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub log: String,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Task {
    pub id: u64,
    pub title: String,
    pub state: State,
    #[serde(default, rename = "type")]
    pub kind: Kind,
    #[serde(default)]
    pub priority: Option<Priority>,
    #[serde(default)]
    pub tags: Vec<String>,
    /// The home folder of the `.tf` that holds the task, relative to `~` (`~` for the home itself):
    /// a play of the task starts an agent there.
    #[serde(default)]
    pub root: String,
    /// The projects of the task: its project chips as paths relative to `~`, or its `root` when it
    /// has none.
    #[serde(default)]
    pub projects: Vec<String>,
    /// The number of tasks of its tree.
    #[serde(default)]
    pub size: usize,
    /// The description, markdown.
    #[serde(default)]
    pub body: String,
    /// The `C:` and `A:` fields of the fold, in order.
    #[serde(default)]
    pub notes: Vec<Note>,
    /// It has an open blocker.
    #[serde(default)]
    pub blocked: bool,
    /// Why a play does not take it, as the ui says it; empty when it does.
    #[serde(default)]
    pub noplay: String,
    /// An agent has it: it is in a running session.
    #[serde(default)]
    pub locked: bool,
    /// The session that has it, by its id: the running one, or the last that changed it.
    #[serde(default)]
    pub attached: Option<u64>,
    /// How far it is in each stage (`progress::STAGES`), with every session that was in the stage with it, the
    /// newest first; empty when no session kept it.
    #[serde(default)]
    pub progress: Vec<(How, Vec<Visit>)>,
    /// The Claude Code session of the task: the one that closed it (the chip of a done task) or
    /// the one that holds it (`in progress`); empty when none is known.
    #[serde(default)]
    pub session: String,
    /// The shell line that resumes that session; empty with no `session`.
    #[serde(default)]
    pub resume: String,
    /// The short hashes of its commits: the commit chips of a done task.
    #[serde(default)]
    pub commits: Vec<String>,
    /// A draft drawn as the plan of a session reworks it (`with_plans`): `tf.md` has it otherwise.
    #[serde(skip)]
    pub reworked: bool,
    /// The tags that rework adds: `tf.md` does not have them yet.
    #[serde(skip)]
    pub new_tags: Vec<String>,
    /// It may be groomed, as the ui says: a draft, a task of the backlog or an open one, which is groomed again,
    /// that no agent has. The first two may be edited then.
    #[serde(default)]
    pub groom: bool,
    /// It is open: it is groomed only with the words of the owner, and not edited.
    #[serde(default)]
    pub regroom: bool,
    /// It is a card of a plan, not a task: `with_plans` makes it.
    #[serde(skip)]
    pub plan: Option<PlanCard>,
}

/// What a card of a plan stands for: a proposal or a question of the session `session`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanCard {
    pub session: u64,
    /// Its key in the plan: `p1`, `q1`.
    pub key: String,
    /// The question waits for the owner, here or in the terminal.
    pub awaits: Awaits,
}

/// Where an unanswered question is answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
pub enum Awaits {
    /// It does not wait: it is answered, or no question.
    #[default]
    #[serde(rename = "")]
    No,
    #[serde(rename = "page")]
    Page,
    /// The terminal asks it; the page only shows it.
    #[serde(rename = "terminal")]
    Terminal,
}

impl Task {
    /// How the page names it: the id of a task, the key of a card of a plan.
    pub fn name(&self) -> String {
        match &self.plan {
            Some(p) => p.key.clone(),
            None => self.id.to_string(),
        }
    }

    /// What the page writes as its status, and the colour of the card. The status says nothing
    /// about a job, nor about a question of a plan, which is no task: these have the name and the
    /// colour of their type.
    pub fn status(&self) -> (&'static str, Color32) {
        let own = self.kind == Kind::Job || self.plan.is_some();
        match self.kind.color().filter(|_| own) {
            Some(color) => (self.kind.name(), color),
            None => (self.state.name(), self.state.color()),
        }
    }

    pub fn color(&self) -> Color32 {
        self.status().1
    }
}

/// A field of the fold: `k` is `C` (the owner) or `A` (the agent); `text` is markdown.
#[derive(Debug, Clone, Deserialize)]
pub struct Note {
    pub k: String,
    pub text: String,
}

/// The graph as JSON: `{"nodes":[{"id":1,"title":"..","state":"todo"}],"edges":[[1,2]]}`, an edge
/// goes from the blocking task to the blocked one.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Input {
    /// The models the owner may pick for an agent of the ui, the default first.
    #[serde(default)]
    pub models: Vec<Model>,
    /// The looks at tasks that no session has yet.
    #[serde(default)]
    pub grooms: Vec<Groom>,
    /// Who Claude Code works for.
    #[serde(default)]
    pub account: Account,
    /// The version of tf that serves the page.
    #[serde(default)]
    pub version: Version,
    /// The projects a task may be created in, as `Task::root`.
    #[serde(default)]
    pub roots: Vec<String>,
    /// Whether it holds every task; else the closed ones may be missing, and a tree may be in parts.
    #[serde(default)]
    pub all: bool,
    pub nodes: Vec<Task>,
    #[serde(default)]
    pub edges: Vec<(u64, u64)>,
    /// From a task to the ones that came from it (`caused by`): it says nothing about the order of the work.
    #[serde(default)]
    pub causes: Vec<(u64, u64)>,
    /// The links of both kinds that a rework adds (`with_plans`): `tf.md` does not have them yet.
    #[serde(skip)]
    pub new_links: Vec<(u64, u64)>,
    #[serde(default)]
    pub sessions: Vec<Session>,
    /// The sessions whose plan the owner saved, the newest first.
    #[serde(default)]
    pub planned: Vec<Session>,
    /// The other ended sessions the server keeps, the newest first.
    #[serde(default)]
    pub history: Vec<Session>,
    /// The plans the agents of the running sessions propose in plan mode (kept in the memory of the
    /// server only): nothing of them is in `tf.md` before the approval.
    #[serde(default)]
    pub plans: Vec<PlanView>,
    /// What the tags mean.
    #[serde(default)]
    pub tags: Vec<Tag>,
}

/// A model of the list of the server.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Model {
    /// The id a play and a start name it by.
    #[serde(rename = "model")]
    pub id: String,
    pub name: String,
    /// What it is good for.
    #[serde(default)]
    pub good: String,
    /// The prices of a million tokens.
    #[serde(default)]
    pub price: String,
}

/// The model a small model recommends for the work, how big it finds it, and why.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Advice {
    /// The id of the model.
    pub model: String,
    pub size: String,
    pub why: String,
}

/// The look of a small model at tasks that nobody plans yet.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Groom {
    /// The tasks, sorted.
    pub ids: Vec<u64>,
    /// It still looks.
    pub looks: bool,
    pub advice: Option<Advice>,
    /// A line for each task whose tags and links it guesses.
    pub guess: Vec<String>,
    /// Why there is no recommendation.
    pub failed: String,
}

/// Who Claude Code works for, in the word of the ui; empty while it does not know.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Account {
    /// `in`, `out` or `unknown`; empty when the ui says nothing of it.
    pub state: String,
    pub email: String,
    /// The subscription: `max`.
    pub plan: String,
    /// `login` or `logout` while that goes on.
    pub doing: String,
    /// The address of the login, for a browser that did not open.
    pub url: String,
    /// Why the last login or logout did not work.
    pub note: String,
}

/// The version of tf the server runs, and how far its update from the page is.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Version {
    /// As `tf version` prints it: `0.3.0 (b63fe36)`.
    pub now: String,
    /// The unix time of its commit; None when it is not known.
    pub at: Option<u64>,
    /// Whether it has a semver tag; else it is a dev version.
    pub stable: bool,
    pub state: Update,
    /// The name of the other version, the last line of the update, who the restart waits for, or what
    /// went wrong: as the state says.
    pub note: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Update {
    #[default]
    Rest,
    Checking,
    Latest,
    Newer,
    Updating,
    Installed,
    Restarting,
    Failed,
}

/// The description of a tag in one project: two projects may describe the same tag, each its own way.
#[derive(Debug, Clone, Deserialize)]
pub struct Tag {
    pub name: String,
    /// The project, as `Task::root`.
    pub root: String,
    pub desc: String,
}

/// The descriptions of the tag `name`, a line each, for the search.
pub fn described(tags: &[Tag], name: &str) -> String {
    let of = tags.iter().filter(|t| t.name == name);
    of.map(|t| t.desc.as_str()).collect::<Vec<_>>().join("\n")
}

/// The same for the eye: each after its project when there are several.
pub fn tag_hint(tags: &[Tag], name: &str) -> String {
    let of: Vec<&Tag> = tags.iter().filter(|t| t.name == name).collect();
    match of[..] {
        [one] => one.desc.clone(),
        _ => {
            let lines = of.iter().map(|t| format!("{}: {}", t.root, t.desc));
            lines.collect::<Vec<_>>().join("\n")
        }
    }
}

/// The description of the tag `name` in the project `root`.
pub fn meaning<'a>(tags: &'a [Tag], root: &str, name: &str) -> Option<&'a str> {
    let of = tags.iter().find(|t| t.root == root && t.name == name);
    of.map(|t| t.desc.as_str())
}

/// A task an agent proposes in plan mode.
#[derive(Debug, Clone, Deserialize)]
pub struct PlanProposal {
    pub key: String,
    /// The id of its card.
    #[serde(default)]
    pub card: u64,
    pub title: String,
    #[serde(default)]
    pub declined: bool,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub after: Vec<String>,
    #[serde(default)]
    pub desc: String,
}

/// How an agent reworks a draft in plan mode: `tf.md` has it after the approval only.
#[derive(Debug, Clone, Deserialize)]
pub struct Rework {
    pub id: u64,
    pub title: String,
    /// The type it gets; a plain task: the draft keeps its own.
    #[serde(default, rename = "type")]
    pub kind: Kind,
    #[serde(default)]
    pub tags: Vec<String>,
    /// The links to add, ids or keys of proposals: what blocks it and what it blocks.
    #[serde(default)]
    pub after: Vec<String>,
    #[serde(default)]
    pub before: Vec<String>,
    /// The tasks it came from.
    #[serde(default)]
    pub cause: Vec<String>,
    /// Empty: the draft keeps its own.
    #[serde(default)]
    pub desc: String,
}

impl Rework {
    /// The rework as the ui reads it (`plan::parse_prepare` of the cli).
    pub fn body(&self) -> String {
        let title: Vec<&str> = self.title.split_whitespace().collect();
        let (kind, title) = (self.kind.name(), title.join(" "));
        let mut out = format!("task: {}\ntype: {kind}\ntitle: {title}\n", self.id);
        for (name, all) in [
            ("tag", &self.tags),
            ("after", &self.after),
            ("before", &self.before),
            ("cause", &self.cause),
        ] {
            out.extend(all.iter().map(|v| format!("{name}: {v}\n")));
        }
        out + "\n" + &self.desc
    }
}

/// A question an agent asks the owner in plan mode; `answer` is empty until the owner answers.
#[derive(Debug, Clone, Deserialize)]
pub struct PlanQuestion {
    pub key: String,
    /// The id of its card.
    #[serde(default)]
    pub card: u64,
    pub text: String,
    #[serde(default)]
    pub answer: String,
    /// The answer may still be changed: the plan is not approved.
    #[serde(default)]
    pub change: bool,
    /// It was changed, and the model does not have the new one yet.
    #[serde(default)]
    pub changed: bool,
    #[serde(default)]
    pub awaits: Awaits,
    /// A word or two on what it is about; may be empty.
    #[serde(default)]
    pub header: String,
    /// The answers the model offers.
    #[serde(default)]
    pub options: Vec<PlanOption>,
    /// Several of them may be chosen.
    #[serde(default)]
    pub multi: bool,
    /// It asks how the session ends: it has no card, the session card shows it (`end_question`).
    #[serde(default)]
    pub ends: bool,
}

/// An answer a question offers.
#[derive(Debug, Clone, Deserialize)]
pub struct PlanOption {
    pub label: String,
    #[serde(default)]
    pub desc: String,
}

/// The plan of the session with the id `session`.
#[derive(Debug, Clone, Deserialize)]
pub struct PlanView {
    pub session: u64,
    #[serde(default)]
    pub proposals: Vec<PlanProposal>,
    #[serde(default)]
    pub drafts: Vec<Rework>,
    #[serde(default)]
    pub questions: Vec<PlanQuestion>,
}

/// `input` with a card for every proposal that is not declined and for every question of its plans.
/// A proposal is linked to what it waits for; a question stands before the task it is about
/// (`asked_of`) and after the ones that left its case open (`causes`), as the cli writes it at the
/// approval, and alone while the plan has no task. A draft the plan reworks is drawn so,
/// with its new links: it is in its tree before `tf.md` says it.
pub fn with_plans(mut input: Input) -> Input {
    let known: HashSet<u64> = input.nodes.iter().map(|t| t.id).collect();
    let closed = |t: &&Task| t.kind == Kind::Job || matches!(t.state, State::Done | State::Rip);
    let closed: HashSet<u64> = input.nodes.iter().filter(closed).map(|t| t.id).collect();
    let mut nodes = Vec::new();
    let (mut edges, mut came): (Vec<(u64, u64)>, Vec<(u64, u64)>) = Default::default();
    // each with whether it is the one of a grooming, which names the type also when it is a plain task
    // of a task, and whether that task was open already
    let mut reworks: Vec<(Rework, bool, bool)> = Vec::new();
    let mut links: Vec<(u64, u64)> = Vec::new();
    for plan in &input.plans {
        let session = input.sessions.iter().find(|s| s.id == plan.session);
        // the open tasks of the session: a question that names none is about all of them
        let own = session.iter().flat_map(|s| &s.tasks).map(|t| t.id);
        let own: Vec<u64> = own
            .filter(|id| known.contains(id) && !closed.contains(id))
            .collect();
        let root = session.map_or(String::new(), |s| s.root.clone());
        let card = |id: u64, key: &str, title: &str, state: State| Task {
            id,
            title: title.to_string(),
            state,
            kind: Kind::Task,
            priority: None,
            tags: Vec::new(),
            root: root.clone(),
            projects: Some(root.clone())
                .filter(|r| !r.is_empty())
                .into_iter()
                .collect(),
            size: 1,
            body: String::new(),
            notes: Vec::new(),
            blocked: false,
            noplay: "planning: it is no task before the plan is approved".into(),
            locked: false,
            attached: None,
            progress: Vec::new(),
            session: String::new(),
            resume: String::new(),
            commits: Vec::new(),
            reworked: false,
            new_tags: Vec::new(),
            groom: false,
            regroom: false,
            plan: Some(PlanCard {
                session: plan.session,
                key: key.to_string(),
                awaits: Awaits::No,
            }),
        };
        let standing: Vec<&PlanProposal> = plan.proposals.iter().filter(|p| !p.declined).collect();
        let end = |a: &String| match a.parse::<u64>() {
            Ok(id) => known.contains(&id).then_some(id),
            Err(_) => standing.iter().find(|x| x.key == *a).map(|x| x.card),
        };
        for p in &standing {
            let mut t = card(p.card, &p.key, &p.title, State::Planning);
            (t.tags, t.body) = (p.tags.clone(), p.desc.clone());
            nodes.push(t);
            for a in &p.after {
                edges.extend(end(a).map(|from| (from, p.card)));
            }
        }
        for d in plan.drafts.iter().filter(|d| known.contains(&d.id)) {
            let blocks: Vec<(u64, u64)> = (d.after.iter().filter_map(end).map(|a| (a, d.id)))
                .chain(d.before.iter().filter_map(end).map(|b| (d.id, b)))
                .collect();
            let causes = d.cause.iter().filter_map(end).map(|c| (c, d.id));
            let causes: Vec<(u64, u64)> = causes.collect();
            // a link the file has already is not new
            links.extend(blocks.iter().filter(|e| !input.edges.contains(e)));
            links.extend(causes.iter().filter(|c| !input.causes.contains(c)));
            edges.extend(blocks);
            came.extend(causes);
            let grooming = session.and_then(|s| s.groomings.iter().find(|g| g.id == d.id));
            let again = grooming.is_some_and(|g| g.todo);
            reworks.push((d.clone(), grooming.is_some(), again));
        }
        for q in plan.questions.iter().filter(|q| !q.ends) {
            // the title of a card is one line; the bar has the text as it was asked
            let line = without_causes(&q.text);
            let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
            let mut t = card(q.card, &q.key, &line, State::Planning);
            t.kind = Kind::Question;
            if let Some(p) = t.plan.as_mut() {
                p.awaits = q.awaits;
            }
            nodes.push(t);
            let of = asked_of(&q.text, &own, &standing, &known);
            edges.extend(of.iter().map(|of| (q.card, *of)));
            let mut from: Vec<u64> = causes(&q.text).iter().filter_map(end).collect();
            if from.is_empty() {
                let planned = of.iter().copied().filter(|id| known.contains(id));
                from = planned.collect();
                if from.is_empty() {
                    from = if own.is_empty() { of } else { own.clone() };
                }
            }
            came.extend(from.into_iter().map(|c| (c, q.card)));
        }
    }
    for (d, groomed, again) in reworks {
        let Some(t) = input.nodes.iter_mut().find(|t| t.id == d.id) else {
            continue;
        };
        t.reworked = true;
        if groomed || d.kind != Kind::Task {
            t.kind = d.kind;
        }
        let was = std::mem::replace(&mut t.title, d.title);
        // the names of the notes that `tf prepare` writes
        let name = match again {
            true => "Wording before it was groomed again",
            false => "Original wording",
        };
        let mut said = format!("{name}: {was}");
        if !d.desc.is_empty() {
            let body = std::mem::replace(&mut t.body, d.desc);
            said.push_str(&format!("\n\n{body}"));
        }
        t.notes.push(Note {
            k: "A".into(),
            text: said.trim().to_string(),
        });
        for tag in d.tags {
            if !t.tags.contains(&tag) {
                t.new_tags.push(tag.clone());
                t.tags.push(tag);
            }
        }
    }
    input.new_links = links;
    input.nodes.extend(nodes);
    for e in edges {
        if !input.edges.contains(&e) {
            input.edges.push(e);
        }
    }
    for c in came {
        if !input.causes.contains(&c) {
            input.causes.push(c);
        }
    }
    input
}

/// The text cut at the causes it names (`^123`, `^p1`): the pieces around them, and their names.
fn cut_causes(text: &str) -> (Vec<&str>, Vec<String>) {
    let (mut pieces, mut names) = (Vec::new(), Vec::new());
    let (mut start, mut from) = (0, 0);
    while let Some(at) = text[from..].find('^').map(|i| from + i) {
        let rest = &text[at + 1..];
        let end = rest.find(|c: char| !c.is_alphanumeric() && c != '_');
        let name = &rest[..end.unwrap_or(rest.len())];
        let digits = name.strip_prefix('p').unwrap_or(name);
        from = at + 1;
        if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
            pieces.push(&text[start..at]);
            names.push(name.to_string());
            (start, from) = (from + name.len(), from + name.len());
        }
    }
    pieces.push(&text[start..]);
    (pieces, names)
}

/// The tasks a text names as a cause, as the cli reads them (`plan::causes`).
fn causes(text: &str) -> Vec<String> {
    cut_causes(text).1
}

/// The text without the causes it names, each with the brackets around it (`plan::without_causes`).
fn without_causes(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(open) = rest.find('(') {
        let close = rest[open + 1..].find(['(', ')']).map(|i| open + 1 + i);
        let Some(close) = close.filter(|c| rest[*c..].starts_with(')')) else {
            out.push_str(&rest[..=open]);
            rest = &rest[open + 1..];
            continue;
        };
        if causes(&rest[open..close]).is_empty() {
            out.push_str(&rest[..=close]);
        } else {
            out.push_str(rest[..open].trim_end());
        }
        rest = &rest[close + 1..];
    }
    out.push_str(rest);
    cut_causes(&out).0.concat().trim_end().to_string()
}

/// The links that place the cards, each from the left one to the right one: what blocks what, and what came
/// from what where that makes no circle. A question that came from the task it unblocks stands just before
/// it: after everything else that places the task.
pub fn order(input: &Input) -> Vec<(u64, u64)> {
    let mut out = input.edges.clone();
    if input.causes.is_empty() {
        return out;
    }
    let mut next: HashMap<u64, Vec<u64>> = HashMap::new();
    for (a, b) in &out {
        next.entry(*a).or_default().push(*b);
    }
    // adds the link when it is new and makes no circle
    let mut add = |out: &mut Vec<(u64, u64)>, a: u64, b: u64| {
        let (mut stack, mut seen) = (vec![b], HashSet::from([b]));
        while let Some(at) = stack.pop() {
            let to = next.get(&at).into_iter().flatten();
            stack.extend(to.copied().filter(|t| seen.insert(*t)));
        }
        if !seen.contains(&a) && !next.get(&a).is_some_and(|n| n.contains(&b)) {
            next.entry(a).or_default().push(b);
            out.push((a, b));
        }
    };
    let mut causes = input.causes.clone();
    causes.sort_unstable_by_key(|(a, b)| (*b, *a));
    // the pairs: `b` came from `a` and blocks it
    let edges: HashSet<(u64, u64)> = input.edges.iter().copied().collect();
    let (pairs, causes): (Vec<_>, Vec<_>) = causes
        .into_iter()
        .partition(|(a, b)| edges.contains(&(*b, *a)));
    for (a, b) in causes {
        add(&mut out, a, b);
    }
    let paired: HashSet<(u64, u64)> = pairs.iter().copied().collect();
    for (a, b) in pairs {
        let mut before: Vec<u64> = out
            .iter()
            .filter(|(p, t)| *t == a && !paired.contains(&(a, *p)))
            .map(|(p, _)| *p)
            .collect();
        before.sort_unstable();
        for p in before {
            add(&mut out, p, b);
        }
    }
    out
}

/// The cards a question stands before: the first proposal (by its key) or task (by its id) its text
/// names, else every open task of the session (`own`), else the first proposal.
fn asked_of(text: &str, own: &[u64], standing: &[&PlanProposal], known: &HashSet<u64>) -> Vec<u64> {
    let named = |word: &str| {
        let key = standing.iter().find(|p| p.key == word).map(|p| p.card);
        key.or_else(|| word.parse().ok().filter(|id| known.contains(id)))
    };
    let text = without_causes(text);
    let named = text.split(|c: char| !c.is_alphanumeric()).find_map(named);
    match named {
        Some(id) => vec![id],
        None if !own.is_empty() => own.to_vec(),
        None => standing.first().map(|p| p.card).into_iter().collect(),
    }
}

/// The question how the session `session` ends, while it waits for the owner.
pub fn end_question(input: &Input, session: u64) -> Option<&PlanQuestion> {
    let plan = input.plans.iter().find(|p| p.session == session)?;
    let mut asked = plan.questions.iter().rev();
    asked.find(|q| q.ends && q.awaits != Awaits::No)
}

/// Who said an entry of the log of a session, or what it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Said {
    Owner,
    Agent,
    /// The answer of the owner to the question in `head`.
    Answer,
    /// A plan, with what the owner decided in `head`.
    Plan,
    /// The `tf` calls of one shell line of the agent (`LogEntry::tf`), with their output.
    Tf,
}

/// A call of `tf`: the line as the agent ran it, and what it does in plain words.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct Call {
    pub line: String,
    pub what: String,
}

/// The `tf` calls of one shell line of the agent.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Calls {
    /// What the agent wanted, in its own words; it may be empty.
    pub goal: String,
    pub calls: Vec<Call>,
    /// Other commands wrote to the output too: it is not in the log.
    pub mixed: bool,
    /// How long the output was, in characters.
    pub size: u64,
}

impl Calls {
    /// What the calls do, a line for each; the ones that say the same are one line with their number.
    pub fn what(&self) -> Vec<String> {
        let mut out: Vec<(&str, usize)> = Vec::new();
        for c in &self.calls {
            match out.iter_mut().find(|(what, _)| *what == c.what) {
                Some((_, n)) => *n += 1,
                None => out.push((&c.what, 1)),
            }
        }
        let line = |(what, n): (&str, usize)| match n {
            1 => what.to_string(),
            n => format!("{what}  ×{n}"),
        };
        out.into_iter().map(line).collect()
    }

    /// The calls as the agent ran them, a line for each.
    pub fn lines(&self) -> String {
        let lines: Vec<&str> = self.calls.iter().map(|c| c.line.as_str()).collect();
        lines.join("\n")
    }
}

/// An entry of the log of a session, as `GET /session/<session>/log` gives it.
#[derive(Debug, Clone, Deserialize)]
pub struct LogEntry {
    pub pos: u64,
    pub at: u64,
    pub kind: Said,
    #[serde(default)]
    pub head: String,
    pub text: String,
    #[serde(default)]
    pub tf: Option<Calls>,
}

impl Input {
    /// Every session the ui has: the running ones, the saved plans, the history.
    pub fn all_sessions(&self) -> impl Iterator<Item = &Session> {
        let rest = self.planned.iter().chain(&self.history);
        self.sessions.iter().chain(rest)
    }
}

/// The cards of a session: its tasks the graph has, and what its plan proposes and asks.
pub fn session_cards(input: &Input, session: &Session) -> BTreeSet<u64> {
    let of = |t: &&Task| match &t.plan {
        Some(p) => p.session == session.id && session.ended.is_none(),
        None => session.tasks.iter().any(|st| st.id == t.id),
    };
    input.nodes.iter().filter(of).map(|t| t.id).collect()
}

/// The tags of a session: the ones of its cards.
pub fn session_tags<'a>(input: &'a Input, session: &Session) -> BTreeSet<&'a str> {
    let cards = session_cards(input, session);
    let tasks = input.nodes.iter().filter(|t| cards.contains(&t.id));
    tasks.flat_map(|t| &t.tags).map(String::as_str).collect()
}

/// The payload of a node: the id of its task.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Payload(pub u64);

pub type TaskGraph = Graph<Payload, (), Directed, DefaultIx, Card, NoEdge>;

/// The most characters of the title of a task, as `TITLE` of the cli: an agent may not write more.
pub const TITLE: usize = 50;

/// The default number of characters of a title on a card.
pub const TITLE_CHARS: usize = 64;

pub fn label(t: &Task, title_chars: usize) -> String {
    let mut chars = t.title.chars();
    let mut title: String = chars.by_ref().take(title_chars).collect();
    if chars.next().is_some() {
        title.push('…');
    }
    if let Some(p) = &t.plan {
        let what = match (t.kind, p.awaits) {
            (Kind::Task, _) => "planning",
            (_, Awaits::Page) => "awaiting answer",
            (_, Awaits::Terminal) => "answer in the terminal",
            (_, Awaits::No) => "answered",
        };
        let kind = match t.kind {
            Kind::Task => String::new(),
            k => format!("  · {}", k.name()),
        };
        return format!("{}  · {what}{kind}\n{title}\n{}", p.key, t.tags.join(" "));
    }
    // the first line of the card has the time of the task, for its id says nothing to a reader, and names
    // the type, in every status: the card has no icon font (`card.rs` draws the type as a badge)
    let mut marks = String::new();
    if t.kind != Kind::Task {
        marks.push_str(&format!("  · {}", t.kind.name()));
    }
    if t.blocked && t.state != State::Done && t.state != State::Rip {
        marks.push_str("  · blocked");
    }
    // a task in progress is locked too: its colour says it
    if t.locked && t.state != State::InProgress {
        marks.push_str("  · locked");
    }
    // the last one, for the colour of the card says it too when there is no room
    if t.state == State::Draft {
        marks.push_str("  · draft");
    }
    // no words on the card: `card.rs` strikes the title
    if t.state == State::Rip {
        marks.push_str("  · rip");
    }
    let mut out = format!("{}{marks}\n{title}", utc(t.id));
    // the priority and the tags are the third line of the card: they hold no spaces and no newlines
    let priority = t.priority.map(|p| format!("+{}", p.name()));
    let chips: Vec<String> = priority.into_iter().chain(t.tags.iter().cloned()).collect();
    if !chips.is_empty() {
        out.push('\n');
        out.push_str(&chips.join(" "));
    }
    out
}

/// The tasks a task waits for and the tasks that wait for it, through any number of links, and the
/// task itself: plain reachability along the edges, nothing of the rules of tf. Where it came from and
/// what came from it are one step: further on is no work of this task.
pub fn cone(input: &Input, id: u64) -> HashSet<u64> {
    cones(input, &BTreeSet::from([id]))
}

/// The union of the cones of `ids`: what a hover and a multiselect light. One walk each way, however many
/// tasks it starts from.
pub fn cones(input: &Input, ids: &BTreeSet<u64>) -> HashSet<u64> {
    let mut out = reach(input, ids, Side::Left);
    out.extend(reach(input, ids, Side::Right));
    for (a, b) in &input.causes {
        if ids.contains(a) {
            out.insert(*b);
        }
        if ids.contains(b) {
            out.insert(*a);
        }
    }
    let known: HashSet<u64> = input.nodes.iter().map(|t| t.id).collect();
    out.retain(|t| known.contains(t));
    out
}

/// A half of the cones of a task, as the page draws them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// What blocks it, directly or through others.
    Left,
    /// What it blocks.
    Right,
}

/// The tasks each task is linked to on the `side`.
fn steps(input: &Input, side: Side) -> HashMap<u64, Vec<u64>> {
    let mut next: HashMap<u64, Vec<u64>> = HashMap::new();
    for (a, b) in &input.edges {
        let (from, to) = if side == Side::Right { (a, b) } else { (b, a) };
        next.entry(*from).or_default().push(*to);
    }
    next
}

/// `ids` and every task on the `side` of them, along the links that order the work.
fn reach(input: &Input, ids: &BTreeSet<u64>, side: Side) -> HashSet<u64> {
    let next = steps(input, side);
    let mut stack: Vec<u64> = ids.iter().copied().collect();
    let mut seen: HashSet<u64> = ids.iter().copied().collect();
    while let Some(at) = stack.pop() {
        let to = next.get(&at).into_iter().flatten();
        stack.extend(to.copied().filter(|to| seen.insert(*to)));
    }
    seen
}

/// The cone of the task `id` on the `side`, without the task itself. Where a task came from is in none.
pub fn half(input: &Input, id: u64, side: Side) -> BTreeSet<u64> {
    let of = reach(input, &BTreeSet::from([id]), side);
    let nodes = input.nodes.iter().map(|t| t.id);
    nodes.filter(|t| *t != id && of.contains(t)).collect()
}

/// The tasks on any way from the task `a` to the task `b` it blocks, without the two.
pub fn between(input: &Input, a: u64, b: u64) -> BTreeSet<u64> {
    let left = half(input, b, Side::Left);
    let mut out = half(input, a, Side::Right);
    out.retain(|t| *t != b && left.contains(t));
    out
}

/// The pairs of the tasks `shown` where the first blocks the second only through tasks that are not
/// shown, sorted: no link joins the two, and one way between them has no shown task on it.
pub fn bridges(input: &Input, shown: &HashSet<u64>) -> Vec<(u64, u64)> {
    let next = steps(input, Side::Right);
    let to = |id: u64| next.get(&id).into_iter().flatten().copied();
    let known: HashSet<u64> = input.nodes.iter().map(|t| t.id).collect();
    let mut out = Vec::new();
    for a in shown.iter().copied() {
        let direct: HashSet<u64> = to(a).collect();
        let hidden = |id: &u64| !shown.contains(id) && known.contains(id);
        let mut stack: Vec<u64> = direct.iter().copied().filter(hidden).collect();
        let mut seen: HashSet<u64> = stack.iter().copied().collect();
        while let Some(at) = stack.pop() {
            for b in to(at).filter(|b| *b != a) {
                if !seen.insert(b) {
                    continue;
                }
                if hidden(&b) {
                    stack.push(b);
                } else if shown.contains(&b) && !direct.contains(&b) {
                    out.push((a, b));
                }
            }
        }
    }
    out.sort_unstable();
    out
}

/// `text` as a code block of markdown, whatever backticks it holds.
pub fn code_block(text: &str) -> String {
    let runs = text.split(|c| c != '`').map(str::len);
    let fence = "`".repeat(runs.max().unwrap_or(0).max(2) + 1);
    format!("{fence}\n{}\n{fence}", text.trim_end())
}

/// What a click on the play button of the tasks `ids` does.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Play {
    /// The tasks the play takes, in the order of `ids`: the ones the ui gives no `noplay`.
    pub ids: Vec<u64>,
    /// Whether the click plays anything: a task is taken.
    pub can: bool,
    /// A line for each session and each project of the taken tasks: who gets them.
    pub lines: Vec<String>,
    /// How many sessions it starts: a new one in each project.
    pub new: usize,
    /// The session that has all of the taken tasks, whose conversation may go on instead, and how many open
    /// tasks it has: these are planned then.
    pub on: Option<(u64, usize)>,
    /// A line for each task that is not taken: its id and why, in the words of the ui.
    pub skipped: Vec<String>,
}

/// What a play of the tasks `ids` does. Which tasks it takes is the word of the ui (`noplay`). They get a new
/// session in each project, whatever session had them before; the owner may go on in the one that has them all.
pub fn play_does(input: &Input, ids: &[u64]) -> Play {
    let picked = |id: &u64| input.nodes.iter().find(|t| t.id == *id);
    let picked: Vec<&Task> = ids.iter().filter_map(picked).collect();
    let taken: Vec<&Task> = picked
        .iter()
        .copied()
        .filter(|t| t.noplay.is_empty())
        .collect();
    let roots: BTreeSet<&str> = taken.iter().map(|t| t.root.as_str()).collect();
    let lines = roots.iter().map(|root| format!("{root}: starts claude"));
    let has = taken.first().and_then(|t| t.attached);
    let has = has.filter(|id| taken.iter().all(|t| t.attached == Some(*id)));
    let has = input.all_sessions().find(|s| Some(s.id) == has);
    let skipped = picked.iter().filter(|t| !t.noplay.is_empty());
    Play {
        ids: taken.iter().map(|t| t.id).collect(),
        can: !taken.is_empty(),
        lines: lines.collect(),
        new: roots.len(),
        on: has.map(|s| (s.id, open_tasks(input, s.id).len())),
        skipped: skipped
            .map(|t| format!("no play: {}  {}", t.id, t.noplay))
            .collect(),
    }
}

/// The tasks of `ids` that may join the session `s`, and a line for each other one that says why not. A card of a
/// plan is no task yet, and is in neither. Nothing at all when the session has all of them.
pub fn joins(
    input: &Input,
    s: &Session,
    ids: impl IntoIterator<Item = u64>,
) -> (Vec<u64>, Vec<String>) {
    let task = |id: u64| input.nodes.iter().find(|t| t.id == id && t.plan.is_none());
    let has = |id: u64| s.tasks.iter().any(|t| t.id == id);
    let picked: Vec<&Task> = ids.into_iter().filter_map(task).collect();
    if picked.iter().all(|t| has(t.id)) {
        return Default::default();
    }
    let why = |t: &Task| -> String {
        let why = match s.adds {
            _ if has(t.id) => "in this session already",
            _ if t.root != s.root => "a task of another project",
            Some(Adds::Groom) if t.groom && t.regroom => "it is groomed again with your words only",
            Some(Adds::Groom) if t.groom => "",
            Some(Adds::Groom) if t.noplay.is_empty() => "it cannot be groomed",
            _ => &t.noplay,
        };
        why.into()
    };
    let (new, not): (Vec<&Task>, Vec<&Task>) = picked.iter().partition(|t| why(t).is_empty());
    let line = |t: &&Task| format!("not added: {}  {}", t.id, why(t));
    (
        new.iter().map(|t| t.id).collect(),
        not.iter().map(line).collect(),
    )
}

/// The open tasks that the session `session` has and that a play takes.
pub fn open_tasks(input: &Input, session: u64) -> Vec<u64> {
    let of = |t: &&Task| t.attached == Some(session) && t.noplay.is_empty();
    input.nodes.iter().filter(of).map(|t| t.id).collect()
}

/// The text of a task without its images, and the images: the name and the file of each. An image is a line
/// `![<name>](images/<file>)`, outside of a code block.
pub fn images(text: &str) -> (String, Vec<(String, String)>) {
    let one = |l: &str| {
        let (name, file) = l.trim().strip_prefix("![")?.split_once("](images/")?;
        let file = file.strip_suffix(')')?;
        let plain = |c: char| c.is_ascii_alphanumeric() || c == '.' || c == '-';
        let good = !file.is_empty() && file.chars().all(plain);
        good.then(|| (name.to_string(), file.to_string()))
    };
    let (mut rest, mut images, mut code) = (Vec::new(), Vec::new(), false);
    for l in text.lines() {
        code ^= l.trim_start().starts_with("```");
        match one(l).filter(|_| !code) {
            Some(image) => images.push(image),
            None => rest.push(l),
        }
    }
    (rest.join("\n").trim_end().to_string(), images)
}

/// The tasks of `ids` that may be groomed, in the word of the ui, as they are picked. An open one is none: it is
/// groomed again by itself, with the words of the owner.
pub fn groomable(input: &Input, ids: &[u64]) -> Vec<u64> {
    let may = |id: &u64| {
        input
            .nodes
            .iter()
            .any(|t| t.id == *id && t.groom && !t.regroom)
    };
    ids.iter().copied().filter(may).collect()
}

/// The values of one mode of a search and how they go together: any of them is enough (OR), or, with
/// `all`, every one must match (AND). No value lets everything through.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Values {
    of: BTreeSet<String>,
    all: bool,
}

impl Values {
    /// With less than two values the mode says nothing: it is dropped, so that two boxes that let
    /// the same through are equal.
    pub fn new(of: BTreeSet<String>, all: bool) -> Values {
        let all = all && of.len() > 1;
        Values { of, all }
    }

    /// The values of a text box: the case and the spaces around do not matter, an empty text is
    /// no value.
    pub fn texts<'a>(of: impl Iterator<Item = &'a str>, all: bool) -> Values {
        let of = of
            .map(|t| t.trim().to_lowercase())
            .filter(|t| !t.is_empty());
        Values::new(of.collect(), all)
    }

    pub fn is_empty(&self) -> bool {
        self.of.is_empty()
    }

    pub fn of(&self) -> &BTreeSet<String> {
        &self.of
    }

    /// Every one must match.
    pub fn all(&self) -> bool {
        self.all
    }

    /// Whether what `is` says of each value lets it through.
    pub fn pass(&self, is: impl Fn(&String) -> bool) -> bool {
        if self.all {
            self.of.iter().all(is)
        } else {
            self.of.is_empty() || self.of.iter().any(is)
        }
    }
}

/// The tasks that match the search: the texts, the tags and the projects narrow each other, and
/// the values of each go together as it says (`Values`). A text matches a task when it
/// fuzzy-matches a sentence of the title or of the description, or is a piece of the id. No text, no tags and no
/// projects is no search: none match. The notes (`C:`, `A:`) are not searched.
pub fn find(input: &Input, texts: &Values, tags: &Values, projects: &Values) -> HashSet<u64> {
    if texts.is_empty() && tags.is_empty() && projects.is_empty() {
        return HashSet::new();
    }
    input
        .nodes
        .iter()
        .filter(|t| {
            texts.pass(|q| tf_search::task(q, &t.name(), &t.title, &t.body).is_some())
                && tags.pass(|g| t.tags.contains(g))
                && projects.pass(|p| t.projects.contains(p))
        })
        .map(|t| t.id)
        .collect()
}

/// Whether a session matches the texts of the search of the left bar. A text (ignoring case)
/// matches when it is a piece of its id or of its Claude session id, when it
/// fuzzy-matches its project, when it finds its title and its summary as it finds a task, or when it finds a task of the session as `find` does: one of the
/// graph, or one its plan proposes. No text matches every
/// session. The notes (`C:`, `A:`) are not searched, as in `find`.
pub fn session_matches(input: &Input, s: &Session, texts: &Values) -> bool {
    texts.pass(|q| session_has(input, s, q))
}

fn session_has(input: &Input, s: &Session, q: &str) -> bool {
    s.id.to_string().contains(q)
        || s.claude.to_lowercase().contains(q)
        || tf_search::fuzzy(q, &s.root).is_some()
        || tf_search::task(q, "", &s.title, &s.summary).is_some()
        || input.nodes.iter().any(|t| {
            t.plan.as_ref().is_some_and(|p| p.session == s.id)
                && tf_search::task(q, "", &t.title, &t.body).is_some()
        })
        || s.tasks.iter().any(|st| {
            st.id.to_string().contains(q)
                || input.nodes.iter().any(|t| {
                    t.id == st.id && tf_search::task(q, &t.name(), &t.title, &t.body).is_some()
                })
        })
}

/// The tasks `query` finds (`tf_search::task`); none for an empty query.
pub fn search(input: &Input, query: &str) -> HashSet<u64> {
    let none = Values::default();
    find(
        input,
        &Values::texts([query].into_iter(), false),
        &none,
        &none,
    )
}

/// The seconds of the replay per second of project time (ids are unix seconds): one per day.
const SECS_PER_ID: f64 = 1.0 / 86400.0;
/// The floor of a pause: the one departure from strict proportion, so that tasks created minutes
/// apart still show as separate steps.
const MIN_DELAY: f64 = 0.05;
/// The cap of a pause.
const MAX_DELAY: f64 = 1.2;

/// The pause, in seconds, of the replay before a task whose id is `gap` after the previous one.
pub fn replay_delay(gap: u64) -> f64 {
    (gap as f64 * SECS_PER_ID).clamp(MIN_DELAY, MAX_DELAY)
}

/// The chips of the panel: a row of the statuses and a row of the types. A
/// task passes when both rows let it through; a row with every chip off (the default) filters
/// nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Chips {
    /// The statuses: `draft`, `todo`, `in progress`, `planning`, `planned`, `backlog`, `done`, `rip`.
    pub draft: bool,
    pub todo: bool,
    pub backlog: bool,
    pub done: bool,
    pub rip: bool,
    /// Only the ui knows it: an open task a running session holds.
    pub in_progress: bool,
    /// Only the ui knows it: a task an agent proposes in plan mode.
    pub planning: bool,
    /// Only the ui knows it: an open task of a saved plan.
    pub planned: bool,
    /// The types.
    pub task: bool,
    pub bug: bool,
    pub question: bool,
    pub job: bool,
    /// The priorities: a task with none set is a medium one.
    pub high: bool,
    pub medium: bool,
    pub low: bool,
}

/// A row of filters in which a task has one value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Facet {
    Status,
    Kind,
    Priority,
    Time,
}

impl Chips {
    /// The chips of one row alone; the row of the time has none of these.
    pub fn row(&self, row: Facet) -> Chips {
        let none = Chips::default();
        match row {
            Facet::Status => Chips {
                task: false,
                bug: false,
                question: false,
                job: false,
                high: false,
                medium: false,
                low: false,
                ..*self
            },
            Facet::Kind => Chips {
                task: self.task,
                bug: self.bug,
                question: self.question,
                job: self.job,
                ..none
            },
            Facet::Priority => Chips {
                high: self.high,
                medium: self.medium,
                low: self.low,
                ..none
            },
            Facet::Time => none,
        }
    }

    /// The chips that are on here or in `o`.
    pub fn plus(self, o: Chips) -> Chips {
        Chips {
            draft: self.draft || o.draft,
            todo: self.todo || o.todo,
            backlog: self.backlog || o.backlog,
            done: self.done || o.done,
            rip: self.rip || o.rip,
            in_progress: self.in_progress || o.in_progress,
            planning: self.planning || o.planning,
            planned: self.planned || o.planned,
            task: self.task || o.task,
            bug: self.bug || o.bug,
            question: self.question || o.question,
            job: self.job || o.job,
            high: self.high || o.high,
            medium: self.medium || o.medium,
            low: self.low || o.low,
        }
    }

    /// The names and the colours of the chips that are on, in the order of the bar.
    pub fn on(&self) -> Vec<(String, Color32)> {
        let state = |on: bool, s: State| (on, s.name(), s.color());
        let muted = theme::colors().muted;
        let kind = |on: bool, k: Kind| (on, k.name(), k.color().unwrap_or(muted));
        let level = |on: bool, p: Priority| (on, p.name(), p.color());
        let all = [
            state(self.draft, State::Draft),
            state(self.todo, State::Todo),
            state(self.in_progress, State::InProgress),
            state(self.planning, State::Planning),
            state(self.planned, State::Planned),
            state(self.backlog, State::Backlog),
            state(self.done, State::Done),
            state(self.rip, State::Rip),
            kind(self.task, Kind::Task),
            kind(self.bug, Kind::Bug),
            kind(self.question, Kind::Question),
            kind(self.job, Kind::Job),
            level(self.high, Priority::High),
            level(self.medium, Priority::Medium),
            level(self.low, Priority::Low),
        ];
        let on = all.into_iter().filter(|(on, ..)| *on);
        on.map(|(_, name, color)| (name.to_string(), color))
            .collect()
    }

    /// These chips with the ones of `row` as `of` has them.
    pub fn with_row(self, row: Facet, of: Chips) -> Chips {
        let others = [Facet::Status, Facet::Kind, Facet::Priority].into_iter();
        let others = others.filter(|r| *r != row).map(|r| self.row(r));
        others.fold(of.row(row), Chips::plus)
    }

    /// No chip of the statuses is on: the row lets every status through.
    pub fn any_state(&self) -> bool {
        ![
            self.draft,
            self.todo,
            self.backlog,
            self.done,
            self.rip,
            self.in_progress,
            self.planning,
            self.planned,
        ]
        .contains(&true)
    }

    /// Whether the chips let through a task of the status `state` and the type `kind`. The status
    /// of a job says nothing, so a chip of a status shows a job only with the one of the jobs.
    pub fn shows(&self, state: State, kind: Kind) -> bool {
        let of_kind = match kind {
            _ if !(self.task || self.bug || self.question || self.job) => {
                kind != Kind::Job || self.any_state()
            }
            Kind::Task => self.task,
            Kind::Bug => self.bug,
            Kind::Question => self.question,
            Kind::Job => self.job,
        };
        of_kind && (self.any_state() || self.of_state(state))
    }

    /// Whether the chips let the priority of the task through. A job has none: a chip of this row
    /// leaves it out.
    pub fn of_priority(&self, t: &Task) -> bool {
        if !(self.high || self.medium || self.low) {
            return true;
        }
        let on = match t.priority.unwrap_or(Priority::Medium) {
            Priority::High => self.high,
            Priority::Medium => self.medium,
            Priority::Low => self.low,
        };
        on && t.kind != Kind::Job
    }

    fn of_state(&self, state: State) -> bool {
        match state {
            State::Draft => self.draft,
            State::Todo => self.todo,
            State::Backlog => self.backlog,
            State::Done => self.done,
            State::Rip => self.rip,
            State::InProgress => self.in_progress,
            State::Planning => self.planning,
            State::Planned => self.planned,
        }
    }
}

/// The state of a card on the page, exactly one at a time. `Lit` is the normal one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    /// A task the view flew to, or one of the session whose card was clicked; it is selected too.
    Focused,
    /// A task the owner picked: the details, the picks of the session, the play.
    Selected,
    /// The normal state: neither of the two above, and not faded.
    Lit,
    /// Outside what is asked for now.
    Faded,
}

/// The state of the card of the task `id`. `focus` are the focused tasks, `picks` the selection and
/// `lit` the tasks that stay lit while the rest is faded: None fades nothing, an empty set fades
/// every task that is not picked.
pub fn look(
    id: u64,
    focus: &BTreeSet<u64>,
    picks: &BTreeSet<u64>,
    lit: Option<&HashSet<u64>>,
) -> Look {
    if focus.contains(&id) {
        Look::Focused
    } else if picks.contains(&id) {
        Look::Selected
    } else if lit.is_none_or(|l| l.contains(&id)) {
        Look::Lit
    } else {
        Look::Faded
    }
}

/// The layout of the cards: the dependency tree, or the tasks pulled together by their tags and
/// their projects; or the graph of the tags (`tags`), which has no card of a task.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Tasks,
    Tags,
    Areas,
}

impl View {
    /// In the order of the tabs.
    pub const ALL: [View; 3] = [View::Tasks, View::Tags, View::Areas];

    /// The name of the tab, which is also its name in the stored layout.
    pub fn name(self) -> &'static str {
        match self {
            View::Tasks => "tasks",
            View::Areas => "areas",
            View::Tags => "tags",
        }
    }

    pub fn named(name: &str) -> Option<View> {
        View::ALL.into_iter().find(|v| v.name() == name)
    }
}

/// The ids of the tasks the chips show.
pub fn by_state(input: &Input, chips: Chips) -> HashSet<u64> {
    let passes = |t: &&Task| chips.shows(t.state, t.kind) && chips.of_priority(t);
    let shown = input.nodes.iter().filter(passes);
    shown.map(|t| t.id).collect()
}

/// The time filter: the ends of an interval of ids, which are unix times, both inclusive. None is
/// no limit at that end.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Span {
    pub from: Option<u64>,
    pub to: Option<u64>,
}

impl Span {
    /// Whether the task `id` is in the interval. A card of a plan has no time yet: it counts as
    /// newer than every task.
    pub fn holds(self, id: u64) -> bool {
        let at = if transient(id) { u64::MAX } else { id };
        self.from.is_none_or(|from| from <= at) && self.to.is_none_or(|to| at <= to)
    }

    /// The two ends on `axis`: an end with no limit stands at its border, and so does one that is
    /// outside of it (a preset may set it there).
    pub fn ends(self, axis: (u64, u64)) -> (u64, u64) {
        let on = |end: Option<u64>, border: u64| end.unwrap_or(border).clamp(axis.0, axis.1);
        (on(self.from, axis.0), on(self.to, axis.1))
    }

    /// Moves the start to `at`: not past the end, and no limit at the first task.
    pub fn set_from(&mut self, axis: (u64, u64), at: u64) {
        let at = at.min(self.ends(axis).1);
        self.from = (at > axis.0).then_some(at);
    }

    /// Moves the end to `at`: not before the start, and no limit at the last task.
    pub fn set_to(&mut self, axis: (u64, u64), at: u64) {
        let at = at.max(self.ends(axis).0);
        self.to = (at < axis.1).then_some(at);
    }
}

/// A usual interval of the time filter, in whole days of UTC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Preset {
    pub name: &'static str,
    /// How many days before today it starts.
    back: u64,
    /// It ends before today; else it has no end, and a new task is in it.
    past: bool,
}

/// The preset the page opens with.
pub const OPENS_WITH: Preset = Preset {
    name: "last 3d",
    back: 2,
    past: false,
};

pub const PRESETS: [Preset; 5] = [
    Preset {
        name: "today",
        back: 0,
        past: false,
    },
    Preset {
        name: "yesterday",
        back: 1,
        past: true,
    },
    // today is one of the days
    OPENS_WITH,
    Preset {
        name: "last 7d",
        back: 6,
        past: false,
    },
    Preset {
        name: "last 30d",
        back: 29,
        past: false,
    },
];

impl Preset {
    /// The interval at the time `now`.
    pub fn span(self, now: u64) -> Span {
        const DAY: u64 = 86400;
        let today = now - now % DAY;
        Span {
            from: Some(today.saturating_sub(self.back * DAY)),
            to: self.past.then(|| today.saturating_sub(1)),
        }
    }
}

/// Which of `PRESETS` are on. A task passes when it is in any of them.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Presets(pub [bool; PRESETS.len()]);

impl Presets {
    /// The ones the page opens with.
    pub fn opening() -> Presets {
        Presets(PRESETS.map(|p| p == OPENS_WITH))
    }

    pub fn any(self) -> bool {
        self.0.contains(&true)
    }

    /// The ones that are on here and not in `o`.
    pub fn without(self, o: Presets) -> Presets {
        let mut out = self;
        for (on, off) in out.0.iter_mut().zip(o.0) {
            *on &= !off;
        }
        out
    }

    /// The interval of all that are on at the time `now`, no limit with none. One interval is enough: every
    /// preset but `yesterday` holds today and has no end, and `yesterday` ends where today starts.
    pub fn span(self, now: u64) -> Span {
        let on = PRESETS.iter().zip(self.0).filter(|(_, on)| *on);
        let all: Vec<Span> = on.map(|(p, _)| p.span(now)).collect();
        let open = all.iter().any(|s| s.to.is_none());
        Span {
            from: all.iter().filter_map(|s| s.from).min(),
            to: all.iter().filter_map(|s| s.to).max().filter(|_| !open),
        }
    }
}

/// The times of the first and of the last task; None when there is no task. The cards of a plan
/// have no time.
pub fn axis(input: &Input) -> Option<(u64, u64)> {
    let ids = || {
        input
            .nodes
            .iter()
            .map(|t| t.id)
            .filter(|id| !transient(*id))
    };
    Some((ids().min()?, ids().max()?))
}

/// `2026-10-18 11:00 UTC`: a unix time, the same on every machine. Every time the page shows is made
/// by it, so every one is in UTC and says so.
pub fn utc(secs: u64) -> String {
    let leap = |y: u64| y.is_multiple_of(4) && (!y.is_multiple_of(100) || y.is_multiple_of(400));
    let mut days = secs / 86400;
    let mut year = 1970;
    while days >= 365 + u64::from(leap(year)) {
        days -= 365 + u64::from(leap(year));
        year += 1;
    }
    let february = 28 + u64::from(leap(year));
    let mut month = 1;
    for len in [31, february, 31, 30, 31, 30, 31, 31, 30, 31, 30] {
        if days < len {
            break;
        }
        days -= len;
        month += 1;
    }
    let (hour, minute) = (secs / 3600 % 24, secs / 60 % 60);
    format!(
        "{year}-{month:02}-{:02} {hour:02}:{minute:02} UTC",
        days + 1
    )
}

/// `input` reduced to the tasks of `keep`; the edges with an end outside it go.
pub fn only(input: &Input, keep: &HashSet<u64>) -> Input {
    let within = |of: &[(u64, u64)]| {
        let kept = of
            .iter()
            .filter(|(a, b)| keep.contains(a) && keep.contains(b));
        kept.copied().collect()
    };
    Input {
        account: input.account.clone(),
        roots: input.roots.clone(),
        new_links: input.new_links.clone(),
        version: input.version.clone(),
        all: input.all,
        nodes: input
            .nodes
            .iter()
            .filter(|t| keep.contains(&t.id))
            .cloned()
            .collect(),
        edges: within(&input.edges),
        causes: within(&input.causes),
        sessions: input.sessions.clone(),
        planned: input.planned.clone(),
        history: input.history.clone(),
        models: input.models.clone(),
        grooms: input.grooms.clone(),
        plans: input.plans.clone(),
        tags: input.tags.clone(),
    }
}

/// A tree: a connected part of the tasks along the links (`order`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tree {
    /// The project most of its tasks have; of several, the first by name. Empty when no task of it
    /// names one.
    pub project: String,
    /// The id that orders it among the trees of its project: the largest of its roots, the tasks
    /// that no other task of the tree blocks. Of all its tasks when it has no root (a cycle).
    pub root: u64,
    /// Its tasks, ascending.
    pub ids: Vec<u64>,
}

/// The trees of the tasks of `input` that `keep` lets through, along the edges between them, in
/// the order of their first task.
pub fn forest(input: &Input, keep: impl Fn(u64) -> bool) -> Vec<Tree> {
    let nodes: Vec<&Task> = input.nodes.iter().filter(|t| keep(t.id)).collect();
    let index: HashMap<u64, usize> = nodes.iter().enumerate().map(|(i, t)| (t.id, i)).collect();
    let mut near = vec![Vec::new(); nodes.len()];
    let mut blocked = HashSet::new();
    for (a, b) in &order(input) {
        if let (Some(&a), Some(&b)) = (index.get(a), index.get(b)) {
            if a != b {
                blocked.insert(nodes[b].id);
            }
            near[a].push(b);
            near[b].push(a);
        }
    }
    let mut seen = vec![false; nodes.len()];
    let mut out = Vec::new();
    for start in 0..nodes.len() {
        if seen[start] {
            continue;
        }
        seen[start] = true;
        let (mut ids, mut stack) = (Vec::new(), vec![start]);
        let mut count: BTreeMap<&str, usize> = BTreeMap::new();
        while let Some(at) = stack.pop() {
            ids.push(nodes[at].id);
            for p in &nodes[at].projects {
                *count.entry(p).or_default() += 1;
            }
            for &n in &near[at] {
                if !std::mem::replace(&mut seen[n], true) {
                    stack.push(n);
                }
            }
        }
        ids.sort_unstable();
        let last = ids[ids.len() - 1];
        let root = ids.iter().rfind(|id| !blocked.contains(id));
        let most = count.values().max().copied();
        let project = count.into_iter().find(|(_, n)| Some(*n) == most);
        out.push(Tree {
            project: project.map_or(String::new(), |(p, _)| p.to_string()),
            root: root.copied().unwrap_or(last),
            ids,
        });
    }
    out
}

/// The number of trees of `input`.
pub fn trees(input: &Input) -> usize {
    forest(input, |_| true).len()
}

/// `input` with the trees of one project together, the projects by name; inside a project the
/// trees go by their root, the newest first. The library lays the trees out in the order of their first task.
pub fn by_project(mut input: Input) -> Input {
    let mut of: HashMap<u64, (String, Reverse<u64>)> = HashMap::new();
    for tree in forest(&input, |_| true) {
        let key = (tree.project, Reverse(tree.root));
        of.extend(tree.ids.iter().map(|id| (*id, key.clone())));
    }
    input.nodes.sort_by(|a, b| of[&a.id].cmp(&of[&b.id]));
    input
}

/// Writes the label of every card again from `input`; the cards, their places and their links stay.
pub fn relabel(g: &mut TaskGraph, input: &Input, title_chars: usize) {
    let tasks: HashMap<u64, &Task> = input.nodes.iter().map(|t| (t.id, t)).collect();
    let ids: Vec<_> = g.nodes_iter().map(|(i, n)| (i, n.payload().0)).collect();
    for (i, id) in ids {
        if let (Some(t), Some(n)) = (tasks.get(&id), g.node_mut(i)) {
            n.set_label(label(t, title_chars));
        }
    }
}

/// The graph of `input`; an edge with an unknown end is skipped.
pub fn build(input: &Input, title_chars: usize) -> TaskGraph {
    let mut g = TaskGraph::new();
    let mut index = HashMap::new();
    for t in &input.nodes {
        let n = g.add_node_with_label(Payload(t.id), label(t, title_chars));
        index.insert(t.id, n);
    }
    for (from, to) in &order(input) {
        if let (Some(a), Some(b)) = (index.get(from), index.get(to)) {
            g.add_edge_with_label(*a, *b, (), String::new());
        }
    }
    paint(&mut g, input, &BTreeSet::new(), &BTreeSet::new(), None);
    g
}

/// Adds the task `t` to `g` with its links to the tasks of `input` that `g` holds already; the
/// other nodes stay as they are. Returns the new node.
pub fn add_task(g: &mut TaskGraph, input: &Input, t: &Task, title_chars: usize) -> NodeIndex {
    let index: HashMap<u64, NodeIndex> = g.nodes_iter().map(|(i, n)| (n.payload().0, i)).collect();
    let n = g.add_node_with_label(Payload(t.id), label(t, title_chars));
    for (from, to) in &order(input) {
        let (a, b) = match (from == &t.id, to == &t.id) {
            (true, false) => (Some(n), index.get(to).copied()),
            (false, true) => (index.get(from).copied(), Some(n)),
            _ => continue,
        };
        if let (Some(a), Some(b)) = (a, b) {
            g.add_edge_with_label(a, b, (), String::new());
        }
    }
    n
}

/// Colours the nodes by state and marks them by their look (`look`): a faded one is dimmed, a
/// selected or a focused one is marked as selected.
pub fn paint(
    g: &mut TaskGraph,
    input: &Input,
    focus: &BTreeSet<u64>,
    picks: &BTreeSet<u64>,
    lit: Option<&HashSet<u64>>,
) {
    let colors: HashMap<u64, Color32> = input.nodes.iter().map(|t| (t.id, t.color())).collect();
    let ids: Vec<_> = g.nodes_iter().map(|(i, n)| (i, n.payload().0)).collect();
    for (i, id) in ids {
        let Some(base) = colors.get(&id) else {
            continue;
        };
        let look = look(id, focus, picks, lit);
        let color = match look {
            Look::Faded => base.gamma_multiply(0.25),
            _ => *base,
        };
        if let Some(n) = g.node_mut(i) {
            n.set_color(color);
            n.set_selected(matches!(look, Look::Focused | Look::Selected));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_span_has_inclusive_ends_that_never_cross_and_no_limit_at_a_border() {
        let axis = (10, 50);
        let mut s = Span::default();
        assert!(s.holds(0) && s.holds(u64::MAX));
        s.set_from(axis, 20);
        s.set_to(axis, 40);
        assert_eq!(
            [19, 20, 40, 41].map(|id| s.holds(id)),
            [false, true, true, false]
        );
        // an end stops at the other one
        s.set_from(axis, 45);
        assert_eq!(s.ends(axis), (40, 40));
        s.set_from(axis, 30);
        s.set_to(axis, 15);
        assert_eq!(s.ends(axis), (30, 30));
        // at its own border an end is no limit, at the other one it is
        s.set_to(axis, 50);
        s.set_from(axis, 10);
        assert_eq!(s, Span::default());
        s.set_from(axis, 50);
        assert_eq!((s.from, s.to), (Some(50), None));
        // a limit is a time: it stays when the axis grows
        assert_eq!(s.ends((5, 90)), (50, 90));
    }

    #[test]
    fn a_card_of_a_plan_is_newer_than_every_task() {
        let holds = |from, to| Span { from, to }.holds(TRANSIENT + 2);
        assert!(holds(None, None) && holds(Some(1790000000), None));
        assert!(!holds(None, Some(1790000000)));
    }

    #[test]
    fn a_preset_is_an_interval_of_whole_days_in_utc() {
        let of = |now: u64| {
            PRESETS.map(|p| {
                let s = p.span(now);
                (p.name, utc(s.from.unwrap()), s.to.map(utc))
            })
        };
        // 2027-01-01, its first second and its last one: the days go over the end of the year
        let day = 1798761600;
        let at = |d: &str| format!("{d} 00:00 UTC");
        let want = [
            ("today", at("2027-01-01"), None),
            (
                "yesterday",
                at("2026-12-31"),
                Some("2026-12-31 23:59 UTC".to_string()),
            ),
            ("last 3d", at("2026-12-30"), None),
            ("last 7d", at("2026-12-26"), None),
            ("last 30d", at("2026-12-03"), None),
        ];
        assert_eq!(of(day), want);
        assert_eq!(of(day + 86399), want);
        // yesterday ends with its last second
        assert!(PRESETS[1].span(day).holds(day - 1) && !PRESETS[1].span(day).holds(day));
        // on an axis that ends before it the interval stands at the border
        let today = PRESETS[0].span(day);
        assert_eq!(today.ends((10, 50)), (50, 50));
        assert!(!today.holds(50));
    }

    #[test]
    fn presets_that_are_on_together_hold_what_any_of_them_holds() {
        const DAY: u64 = 86400;
        let now = 1798761600 + DAY / 2;
        let times: Vec<u64> = (0..80).map(|i| now + DAY - i * DAY / 2).collect();
        // the first and the last second of the days count too
        let edges = (0..40).flat_map(|i| [1798761600 - i * DAY, 1798761600 - i * DAY - 1]);
        let times: Vec<u64> = times.into_iter().chain(edges).collect();
        for bits in 1..1 << PRESETS.len() {
            let on = Presets(std::array::from_fn(|i| bits >> i & 1 == 1));
            let any = |t: u64| {
                let mut all = PRESETS.iter().zip(on.0);
                all.any(|(p, on)| on && p.span(now).holds(t))
            };
            for t in &times {
                assert_eq!(on.span(now).holds(*t), any(*t), "{on:?} at {}", utc(*t));
            }
        }
        assert_eq!(Presets::default().span(now), Span::default());
        assert_eq!(Presets::opening().span(now), OPENS_WITH.span(now));
    }

    #[test]
    fn the_axis_goes_from_the_first_task_to_the_last_without_the_cards_of_a_plan() {
        let of = |ids: &[u64]| {
            let node = |id| format!(r#"{{"id":{id},"title":"a","state":"todo"}}"#);
            let nodes: Vec<String> = ids.iter().map(node).collect();
            axis(&serde_json::from_str(&format!(r#"{{"nodes":[{}]}}"#, nodes.join(","))).unwrap())
        };
        assert_eq!(of(&[30, 10, TRANSIENT + 2, 20]), Some((10, 30)));
        assert_eq!(of(&[7]), Some((7, 7)));
        assert_eq!(of(&[TRANSIENT + 2]), None);
        assert_eq!(of(&[]), None);
    }

    #[test]
    fn a_time_is_written_in_utc() {
        for (secs, text) in [
            (0, "1970-01-01 00:00"),
            (951782400, "2000-02-29 00:00"),
            (1709251199, "2024-02-29 23:59"),
            (1709251200, "2024-03-01 00:00"),
            (1735689599, "2024-12-31 23:59"),
            (1792321201, "2026-10-18 11:00"),
        ] {
            assert_eq!(utc(secs), format!("{text} UTC"));
        }
    }

    #[test]
    fn replay_delay_is_proportional_floored_and_capped() {
        assert_eq!(replay_delay(86400 / 2), 0.5);
        assert_eq!(replay_delay(86400 / 4), 0.25);
        assert_eq!(replay_delay(0), MIN_DELAY);
        assert_eq!(replay_delay(60), MIN_DELAY);
        assert_eq!(replay_delay(86400 * 30), MAX_DELAY);
    }

    #[test]
    fn a_blocked_open_task_says_so_on_its_card() {
        let input: Input = serde_json::from_str(
            r#"{"nodes":[
                {"id":2,"title":"b","state":"todo","blocked":true},
                {"id":3,"title":"c","state":"done","blocked":true}]}"#,
        )
        .unwrap();
        assert_eq!(
            label(&input.nodes[0], 64),
            "1970-01-01 00:00 UTC  · blocked\nb"
        );
        assert_eq!(label(&input.nodes[1], 64), "1970-01-01 00:00 UTC\nc");
    }

    #[test]
    fn the_project_comes_with_a_task_and_a_session() {
        let input: Input = serde_json::from_str(
            r#"{"nodes":[{"id":1,"title":"a","state":"todo","root":"dev/a","projects":["dev/a/sub"]},
                {"id":2,"title":"b","state":"todo"}],
                "sessions":[{"id":1,"root":"dev/a","tasks":[]}]}"#,
        )
        .unwrap();
        assert_eq!(input.nodes[0].root, "dev/a");
        assert_eq!(input.nodes[0].projects, ["dev/a/sub"]);
        assert!(input.nodes[1].root.is_empty() && input.nodes[1].projects.is_empty());
        assert_eq!(input.sessions[0].root, "dev/a");
    }

    #[test]
    fn the_plans_of_the_sessions_come_with_the_graph() {
        let input: Input = serde_json::from_str(
            r#"{"nodes":[],"plans":[{"session":5,"proposals":[{"key":"p1","title":"t","declined":true,"tags":["a"],"after":["5"],"desc":"d"}],"questions":[{"key":"q1","text":"why","answer":""}]}]}"#,
        )
        .unwrap();
        let p = &input.plans[0];
        assert_eq!(
            (
                p.session,
                p.proposals[0].declined,
                p.questions[0].answer.as_str()
            ),
            (5, true, "")
        );
        assert_eq!(only(&input, &HashSet::new()).plans.len(), 1);
        assert!(serde_json::from_str::<Input>(r#"{"nodes":[]}"#)
            .unwrap()
            .plans
            .is_empty());
    }

    #[test]
    fn a_draft_is_drawn_as_the_plan_reworks_it_and_goes_back_without_the_plan() {
        let nodes = r#""nodes":[{"id":1,"title":"raw","state":"draft","body":"words","tags":["old"]},
            {"id":2,"title":"b","state":"todo"},{"id":3,"title":"c","state":"todo"}],"edges":[[2,1]]"#;
        let plan = format!(
            r#""plans":[{{"session":1,"proposals":[{{"key":"p1","card":{},"title":"new","after":["1"]}}],
            "drafts":[{{"id":1,"title":"clear","tags":["old","ui"],"after":["2","p1","99"],"before":["3"],"desc":"text"}}]}}]"#,
            TRANSIENT + 2
        );
        let read = |s: String| with_plans(serde_json::from_str(&s).unwrap());
        let i = read(format!("{{{nodes},{plan}}}"));
        let t = &i.nodes[0];
        assert_eq!((t.title.as_str(), t.body.as_str()), ("clear", "text"));
        assert_eq!(t.tags, ["old", "ui"]);
        // what the file has is not new
        assert_eq!(t.new_tags, ["ui"]);
        assert_eq!(i.new_links, [(TRANSIENT + 2, 1), (1, 3)]);
        assert!(t.reworked && t.state == State::Draft);
        assert_eq!(t.notes[0].text, "Original wording: raw\n\nwords");
        // a link the file has already is one edge, an unknown end none
        let p1 = TRANSIENT + 2;
        let edges: BTreeSet<_> = i.edges.iter().copied().collect();
        assert_eq!(edges, BTreeSet::from([(2, 1), (1, p1), (p1, 1), (1, 3)]));
        assert_eq!(i.edges.len(), 4);
        let i = read(format!("{{{nodes}}}"));
        assert_eq!((i.nodes[0].title.as_str(), i.edges.len()), ("raw", 1));
    }

    #[test]
    fn a_question_stands_before_the_task_it_is_about_and_after_its_cause() {
        // the plan of a session with the tasks `tasks`: two proposals, one declined, one question
        type Links = Vec<(u64, u64)>;
        let of = |tasks: &[u64], text: &str, proposals: bool| -> (Links, Links) {
            let tasks: Vec<String> = tasks.iter().map(|t| format!(r#"{{"id":{t}}}"#)).collect();
            let list = r#"{"key":"p1","card":91,"title":"no","declined":true},
                {"key":"p2","card":92,"title":"a"},{"key":"p3","card":93,"title":"b"}"#;
            let list = if proposals { list } else { "" };
            let json = format!(
                r#"{{"nodes":[{{"id":5,"title":"t","state":"todo"}},{{"id":6,"title":"u","state":"todo"}}],
                "sessions":[{{"id":1,"tasks":[{}]}}],
                "plans":[{{"session":1,"proposals":[{list}],
                "questions":[{{"key":"q1","card":99,"text":"{text}"}}]}}]}}"#,
                tasks.join(",")
            );
            let i = with_plans(serde_json::from_str(&json).unwrap());
            (i.edges, i.causes)
        };
        // what the text names wins: a key, or the id of a task; it came from the task that is planned
        assert_eq!(
            of(&[5], "p3: which colour?", true),
            (vec![(99, 93)], vec![(5, 99)])
        );
        assert_eq!(
            of(&[5], "is `6` needed?", true),
            (vec![(99, 6)], vec![(6, 99)])
        );
        // the cause it names is not what it is about
        assert_eq!(
            of(&[5], "which? (from ^6, ^p2, ^77)", true),
            (vec![(99, 5)], vec![(6, 99), (92, 99)])
        );
        // a declined key, a part of a word and an unknown number name nothing: every task of the session
        assert_eq!(of(&[5], "p1, xp3 or 77?", true).0, [(99, 5)]);
        assert_eq!(
            of(&[5, 6], "which?", true),
            (vec![(99, 5), (99, 6)], vec![(5, 99), (6, 99)])
        );
        // no task yet: the first proposal that stands
        assert_eq!(of(&[], "which?", true), (vec![(99, 92)], vec![(92, 99)]));
        // no task at all: it stands alone
        assert_eq!(of(&[], "which?", false), (vec![], vec![]));
    }

    #[test]
    fn the_causes_of_a_text_are_read_as_the_cli_reads_them() {
        assert_eq!(causes("Which (from ^12, ^p3)? 5^2 ^x"), ["12", "p3", "2"]);
        for (text, left) in [
            ("Which db? (from ^12)", "Which db?"),
            (
                "Which db (sqlite, or none)? ^p1",
                "Which db (sqlite, or none)?",
            ),
            ("Which (^1) db?", "Which db?"),
            ("ünï ((a ^1) ^ü (b", "ünï ( ^ü (b"),
        ] {
            assert_eq!(without_causes(text), left);
        }
    }

    #[test]
    fn a_cause_places_a_task_only_where_it_makes_no_circle() {
        let mut i = input();
        i.nodes = (1..7)
            .map(|id| Task {
                id,
                ..i.nodes[0].clone()
            })
            .collect();
        i.edges = vec![(4, 2), (2, 5)];
        // 4 came from the task it unblocks, 1 and 3 came from each other
        i.causes = vec![(2, 4), (3, 1), (1, 3), (5, 4), (4, 2), (2, 6)];
        assert_eq!(order(&i), [(4, 2), (2, 5), (3, 1), (2, 6)]);
        assert_eq!(cone(&i, 4), HashSet::from([2, 4, 5]));
        i.edges = vec![(1, 2)];
        i.causes = vec![(2, 3), (3, 4)];
        // one step, and from the task itself only
        assert_eq!(cone(&i, 1), HashSet::from([1, 2]));
        assert_eq!(cone(&i, 2), HashSet::from([1, 2, 3]));
        assert_eq!(cone(&i, 3), HashSet::from([2, 3, 4]));
        assert_eq!(only(&i, &HashSet::from([2, 3])).causes, [(2, 3)]);
    }

    #[test]
    fn a_question_that_came_from_the_task_it_unblocks_is_placed_just_before_it() {
        // 1 blocks 2, 2 blocks 3, and 3 came from 4; 5 and 6 are questions of 3, 8 is one of 7
        let json = r#"{"nodes":[],"edges":[[1,2],[2,3],[5,3],[6,3],[8,7]],
            "causes":[[3,5],[3,6],[4,3],[7,8]]}"#;
        let i: Input = serde_json::from_str(json).unwrap();
        let mut new = order(&i).split_off(i.edges.len());
        new.sort_unstable();
        // after all that is before 3, not after each other; nothing is before 7
        assert_eq!(new, [(2, 5), (2, 6), (4, 3), (4, 5), (4, 6)]);
    }

    #[test]
    fn sessions_come_with_the_graph() {
        let i: Input = serde_json::from_str(
            r#"{"nodes":[],"sessions":[{"id":5,"at":9,"tasks":[{"id":5,"status":"working"},{"id":6,"status":"pending"}]}]}"#,
        )
        .unwrap();
        assert_eq!(i.sessions[0].tasks[0].status, Status::Working);
        assert_eq!(i.sessions[0].tasks.len(), 2);
        assert!(serde_json::from_str::<Input>(r#"{"nodes":[]}"#)
            .unwrap()
            .sessions
            .is_empty());
        let h: Input = serde_json::from_str(
            r#"{"nodes":[],"history":[{"id":5,"at":9,"ended":12,"tasks":[]}]}"#,
        )
        .unwrap();
        assert_eq!(h.history[0].ended, Some(12));
        assert!(serde_json::from_str::<Input>(r#"{"nodes":[]}"#)
            .unwrap()
            .history
            .is_empty());
        assert_eq!(crate::app::ago(5), "5s");
        assert_eq!(crate::app::ago(125), "2m");
        assert_eq!(crate::app::ago(7300), "2h");
    }

    fn text(q: &str) -> Values {
        Values::texts([q].into_iter(), false)
    }

    fn any(of: &[&str]) -> Values {
        Values::new(of.iter().map(|s| s.to_string()).collect(), false)
    }

    fn input() -> Input {
        serde_json::from_str(
            r#"{"nodes":[
                {"id":1,"title":"first","state":"done","tags":["t"],"size":2},
                {"id":2,"title":"second","state":"todo","body":"Has a Hidden word.","notes":[{"k":"A","text":"only in a note"}]},
                {"id":3,"title":"a title that is much longer than the limit of the label of a card, so it is cut","state":"backlog"}],
                "edges":[[1,2],[2,3],[2,99]]}"#,
        )
        .unwrap()
    }

    #[test]
    fn a_session_is_found_by_its_ids_its_project_and_the_text_of_its_tasks() {
        let i = input();
        let s: Session = serde_json::from_str(
            r#"{"id":1,"root":"dev/Proj","claude":"d746a8bc-01a1-4548-94b5-e74de1e25e00",
                "tasks":[{"id":2},{"id":77}]}"#,
        )
        .unwrap();
        for q in [
            "",
            "  ",
            "1",
            "d746",
            "E74DE1",
            "proj",
            "2",
            "77",
            "second",
            "hidden word",
            "SECOND",
        ] {
            assert!(session_matches(&i, &s, &text(q)), "{q}");
        }
        // the title of a task that is not of the plan, the note of a task and a word nobody has
        for q in ["first", "only in a note", "zzz", "999"] {
            assert!(!session_matches(&i, &s, &text(q)), "{q}");
        }
    }

    #[test]
    fn the_task_search_is_fuzzy_inside_a_word_and_exact_on_the_id() {
        let i = input();
        // the title "second": letters in order
        assert!(search(&i, "scnd").contains(&2));
        assert!(!search(&i, "scnd").contains(&1));
        // the description "Has a Hidden word.": not letters scattered over several words
        assert!(search(&i, "hidden wo").contains(&2));
        assert!(!search(&i, "hdnwd").contains(&2));
        // the id is exact
        assert!(search(&i, "2").contains(&2));
    }

    #[test]
    fn a_session_is_found_by_a_sentence_of_one_of_its_tasks_and_by_its_project() {
        let mut i = input();
        i.nodes[0].body = "It is long. And short.".into();
        let s: Session = serde_json::from_str(r#"{"id":9,"tasks":[{"id":2}]}"#).unwrap();
        assert!(session_matches(&i, &s, &text("scnd")));
        assert!(!session_matches(&i, &s, &text("hdnwd")));
        assert!(session_matches(&i, &s, &text("hddn wrd")));
        let s: Session =
            serde_json::from_str(r#"{"id":9,"root":"dev/app","tasks":[{"id":1},{"id":2}]}"#)
                .unwrap();
        assert!(session_matches(&i, &s, &text("it long")));
        // words of two sentences, and words of two tasks
        assert!(!session_matches(&i, &s, &text("long short")));
        assert!(!session_matches(&i, &s, &text("short hidden")));
        // the project is one word, as a tag
        assert!(session_matches(&i, &s, &text("dvapp")));
        assert!(!session_matches(&i, &s, &text("dev zzz")));
    }

    #[test]
    fn graph_has_nodes_and_known_edges() {
        let g = build(&input(), TITLE_CHARS);
        assert_eq!(g.node_count(), 3);
        assert_eq!(g.edge_count(), 2);
    }

    #[test]
    fn label_is_the_time_and_the_cut_title() {
        let i = input();
        assert_eq!(
            label(&i.nodes[0], TITLE_CHARS),
            "1970-01-01 00:00 UTC\nfirst\nt"
        );
        assert!(label(&i.nodes[2], TITLE_CHARS).ends_with('…'));
    }

    #[test]
    fn label_has_the_tags_as_third_line() {
        let i = input();
        let mut t = i.nodes[0].clone();
        t.tags = vec!["a".into(), "b".into()];
        assert_eq!(label(&t, TITLE_CHARS), "1970-01-01 00:00 UTC\nfirst\na b");
        t.tags.clear();
        assert_eq!(label(&t, TITLE_CHARS), "1970-01-01 00:00 UTC\nfirst");
        // a draft says it last: its colour says it too
        t.id = 1_798_467_778;
        (t.state, t.blocked) = (State::Draft, true);
        let first = "2026-12-28 14:22 UTC  · blocked  · draft\nfirst";
        assert_eq!(label(&t, TITLE_CHARS), first);
    }

    #[test]
    fn cone_goes_both_ways_and_search_matches_titles_and_ids() {
        let i = input();
        assert_eq!(cone(&i, 2), HashSet::from([1, 2, 3]));
        assert_eq!(cone(&i, 1), HashSet::from([1, 2, 3]));
        assert_eq!(cone(&i, 3), HashSet::from([1, 2, 3]));
        assert_eq!(cones(&i, &BTreeSet::from([1, 3])), HashSet::from([1, 2, 3]));
        assert!(cones(&i, &BTreeSet::new()).is_empty());
        assert_eq!(search(&i, "SECON"), HashSet::from([2]));
        // the letters of `sec` are in the long title of 3 too, but not in one word
        assert_eq!(search(&i, "SEC"), HashSet::from([2]));
        assert_eq!(search(&i, "3"), HashSet::from([3]));
        assert!(search(&i, "  ").is_empty());
        // the description is searched, the notes are not
        assert_eq!(search(&i, "hidden"), HashSet::from([2]));
        assert!(search(&i, "only in a note").is_empty());
    }

    #[test]
    fn the_tags_and_the_text_narrow_each_other() {
        let i = input();
        assert_eq!(
            find(&i, &text(""), &any(&["t"]), &any(&[])),
            HashSet::from([1])
        );
        assert!(find(&i, &text("second"), &any(&["t"]), &any(&[])).is_empty());
        assert_eq!(
            find(&i, &text("first"), &any(&["t"]), &any(&[])),
            HashSet::from([1])
        );
        // any of the tags, or all of them
        let two = ["t", "other"].map(str::to_string);
        for (all, found) in [(false, vec![1]), (true, vec![])] {
            let tags = Values::new(BTreeSet::from(two.clone()), all);
            let found = HashSet::from_iter(found);
            assert_eq!(find(&i, &text(""), &tags, &any(&[])), found);
        }
        assert!(find(&i, &text(" "), &any(&[]), &any(&[])).is_empty());
    }

    #[test]
    fn several_texts_find_what_any_of_them_finds_or_what_all_do() {
        let i = input();
        let texts = |q: &[&str], all| Values::texts(q.iter().copied(), all);
        let found = |q: &[&str], all| find(&i, &texts(q, all), &any(&[]), &any(&[]));
        assert_eq!(found(&["first", "SECOND"], false), HashSet::from([1, 2]));
        assert!(found(&["first", "second"], true).is_empty());
        assert_eq!(found(&["second", "hidden"], true), HashSet::from([2]));
        // an empty text is no value, in both modes
        assert_eq!(found(&["second", " "], true), HashSet::from([2]));
        assert_eq!(found(&["second", ""], false), HashSet::from([2]));
        // the mode of one value says nothing
        assert_eq!(texts(&["a"], true), texts(&[" A "], false));
        let s: Session = serde_json::from_str(r#"{"id":9,"tasks":[{"id":2}]}"#).unwrap();
        assert!(session_matches(&i, &s, &texts(&["zzz", "second"], false)));
        assert!(!session_matches(&i, &s, &texts(&["zzz", "second"], true)));
        assert!(session_matches(&i, &s, &texts(&["9", "second"], true)));
    }

    #[test]
    fn a_task_of_any_chosen_project_is_found_and_the_tags_still_narrow() {
        let mut i = input();
        i.nodes[0].projects = vec!["dev/a".into()];
        i.nodes[1].projects = vec!["dev/b".into(), "dev/b/web".into()];
        i.nodes[2].projects = vec!["dev/c".into()];
        let (a, b) = (i.nodes[0].id, i.nodes[1].id);
        assert_eq!(
            find(&i, &text(""), &any(&[]), &any(&["dev/a"])),
            HashSet::from([a])
        );
        // any of the chosen projects, not all of them
        assert_eq!(
            find(&i, &text(""), &any(&[]), &any(&["dev/a", "dev/b/web"])),
            HashSet::from([a, b])
        );
        assert_eq!(
            find(&i, &text(""), &any(&["t"]), &any(&["dev/a", "dev/b"])),
            HashSet::from([a])
        );
        assert!(find(&i, &text("first"), &any(&[]), &any(&["dev/b"])).is_empty());
        assert!(find(&i, &text(""), &any(&[]), &any(&["dev"])).is_empty());
    }

    #[test]
    fn numbers_are_short_and_a_code_block_holds_any_backticks() {
        let counts = [0, 999, 12_340, 999_949, 1_900_000].map(short_count);
        assert_eq!(counts, ["0", "999", "12.3k", "999.9k", "1.9M"]);
        let times = [45, 720, 3_900].map(short_time);
        assert_eq!(times, ["45s", "12m", "1h 05m"]);
        assert_eq!(code_block("a\n"), "```\na\n```");
        assert_eq!(code_block("```\nx\n```"), "````\n```\nx\n```\n````");
        let row = |model: &str, n: u64, cost: u64, unpriced: u64| {
            Row::from((model.to_string(), n, n, n, n, cost, unpriced))
        };
        let (a, b, c) = (row("a", 1, 10, 0), row("b", 2, 20, 1), row("a", 3, 30, 0));
        let all = sum([&a, &b, &c]);
        assert_eq!((all.tokens(), all.cost, all.unpriced), (18, 60, 1));
        let models = by_model(&[&[b.clone(), a], &[c]]);
        assert_eq!(models, [row("a", 4, 40, 0), b]);
        assert_eq!(sum(&models), all);
        let cost = |cost: u64, unpriced: u64| {
            short_cost(Used {
                cost,
                unpriced,
                ..Used::default()
            })
        };
        for (micro, unpriced, text) in [
            (0, 0, "+$0.00"),
            (0, 2, "?"),
            (9_999, 0, "<$0.01"),
            (40_000, 0, "+$0.04"),
            (4_119_999, 3, "+$4.12?"),
            (99_994_999, 0, "+$99.99"),
            (99_996_000, 0, "+$100"),
            (128_400_000, 0, "+$128"),
        ] {
            assert_eq!(cost(micro, unpriced), text);
        }
    }

    #[test]
    fn a_play_says_what_it_does_in_each_project() {
        let mut i = input();
        i.nodes[0].root = "dev/a".into();
        i.nodes[1].root = "dev/b".into();
        i.nodes[2].root = "dev/c".into();
        let (a, b, c) = (i.nodes[0].id, i.nodes[1].id, i.nodes[2].id);
        // nobody anywhere: the ui starts claude
        let play = play_does(&i, &[a]);
        assert!(play.can);
        assert_eq!(play.lines, ["dev/a: starts claude"]);
        let play = play_does(&i, &[c, a, b]);
        assert!(play.can);
        assert_eq!(play.ids, [c, a, b]);
        assert_eq!(
            play.lines,
            [
                "dev/a: starts claude",
                "dev/b: starts claude",
                "dev/c: starts claude"
            ]
        );
        assert!(!play_does(&i, &[]).can);
    }

    #[test]
    fn an_open_task_is_groomed_with_words_only_whatever_its_state_says() {
        let i: Input = serde_json::from_str(
            r#"{"nodes":[{"id":1,"title":"a","state":"inprogress","groom":true,"regroom":true},{"id":2,"title":"b","state":"planned","groom":true,"regroom":true},
            {"id":3,"title":"c","state":"draft","groom":true}]}"#,
        )
        .unwrap();
        assert_eq!(groomable(&i, &[1, 2, 3]), [3]);
    }

    #[test]
    fn a_play_may_go_on_in_the_session_that_has_all_its_tasks() {
        let i: Input = serde_json::from_str(
            r#"{"nodes":[{"id":1,"title":"a","state":"todo","root":"p","attached":9},
            {"id":2,"title":"b","state":"todo","root":"p","attached":9},{"id":3,"title":"c","state":"todo","root":"p"}],
            "history":[{"id":9,"tasks":[{"id":1},{"id":2}]}]}"#,
        )
        .unwrap();
        let of = |ids: &[u64]| play_does(&i, ids);
        assert_eq!((of(&[1]).new, of(&[1]).on), (1, Some((9, 2))));
        assert_eq!(of(&[1, 3]).on, None);
        // it is found by its id and by a task of it
        for q in ["9", "1"] {
            let q = Values::texts([q].into_iter(), false);
            assert!(session_matches(&i, &i.history[0], &q));
        }
    }

    #[test]
    fn a_play_takes_the_tasks_the_ui_lets_it_take() {
        let mut i = input();
        for t in &mut i.nodes {
            t.root = "dev/a".into();
        }
        let (a, b, c) = (i.nodes[0].id, i.nodes[1].id, i.nodes[2].id);
        // the ui says which task has no play and why: the page only repeats it
        i.nodes[1].noplay = "done: only an open task is played".into();
        i.nodes[2].noplay = "locked: a task of the running session 7".into();
        i.nodes[2].locked = true;
        let play = play_does(&i, &[a, b, c]);
        assert!(play.can);
        assert_eq!(play.ids, [a]);
        assert_eq!(play.lines, ["dev/a: starts claude"]);
        assert_eq!(
            play.skipped,
            [
                format!("no play: {b}  done: only an open task is played"),
                format!("no play: {c}  locked: a task of the running session 7"),
            ]
        );
        // none is taken: no play, and the reasons are all it says
        let play = play_does(&i, &[b, c]);
        assert!(!play.can && play.ids.is_empty() && play.lines.is_empty());
        assert_eq!(play.skipped.len(), 2);
        // a locked card says so on its id line
        assert!(label(&i.nodes[2], 64).contains("  · locked\n"));
        assert!(!label(&i.nodes[0], 64).contains("locked"));
        // both come with the graph, and so does the word that the page may end a session
        let i: Input = serde_json::from_str(
            r#"{"nodes":[{"id":1,"title":"a","state":"todo","noplay":"locked: x","locked":true},
                         {"id":2,"title":"b","state":"todo"}],
                "sessions":[{"id":1,"ends":true,"tasks":[]},{"id":2,"tasks":[]}]}"#,
        )
        .unwrap();
        assert_eq!(
            (i.nodes[0].noplay.as_str(), i.nodes[0].locked),
            ("locked: x", true)
        );
        assert_eq!((i.nodes[1].noplay.as_str(), i.nodes[1].locked), ("", false));
        assert!(i.sessions[0].ends && !i.sessions[1].ends);
    }

    #[test]
    fn a_session_carries_the_agent_the_ui_started() {
        let i: Input = serde_json::from_str(
            r#"{"nodes":[],"sessions":[
                {"id":1,"root":"dev/a","claude":"u-1","resume":"tf resume u-1","tasks":[],"agent":{"name":"claude","state":"plan ready",
                 "log":"~/.tf/.agents/5.log","note":""}},
                {"id":2,"tasks":[]}]}"#,
        )
        .unwrap();
        let started = i.sessions[0].agent.as_ref().unwrap();
        assert_eq!(
            (started.name.as_str(), started.state),
            ("claude", AgentState::Ready)
        );
        assert_eq!(i.sessions[1].agent, None);
        assert_eq!(i.sessions[0].claude, "u-1");
        assert_eq!(i.sessions[0].resume, "tf resume u-1");
        assert_eq!(i.sessions[1].claude, "");
    }

    #[test]
    fn only_keeps_the_tasks_and_the_edges_between_them() {
        let o = only(&input(), &HashSet::from([1, 2]));
        assert_eq!(o.nodes.len(), 2);
        assert_eq!(o.edges, [(1, 2)]);
    }

    /// The chips of the open states, as the owner sets them to see the work that is left.
    fn open() -> Chips {
        Chips {
            draft: true,
            todo: true,
            backlog: true,
            ..Chips::default()
        }
    }

    /// `input` reduced to the tasks whose state the chips show.
    fn by_state(input: &Input, chips: Chips) -> Input {
        only(input, &super::by_state(input, chips))
    }

    #[test]
    fn by_state_keeps_the_tasks_of_the_chips_that_are_on() {
        let mut i = input();
        i.nodes[0].state = State::Done;
        i.nodes[1].state = State::Rip;
        let every = Chips {
            done: true,
            rip: true,
            ..open()
        };
        assert_eq!(by_state(&i, every).nodes.len(), i.nodes.len());
        let only_done = Chips {
            done: true,
            ..Chips::default()
        };
        let kept = by_state(&i, only_done);
        assert!(kept.nodes.iter().any(|t| t.state == State::Done));
        assert!(kept.nodes.iter().all(|t| t.state != State::Rip));
    }

    #[test]
    fn with_no_chip_of_a_state_on_every_state_is_let_through() {
        let mut i = input();
        i.nodes[0].state = State::Done;
        i.nodes[1].state = State::Rip;
        // the default: no chip is on
        let none = Chips::default();
        assert!(none.any_state());
        assert_eq!(by_state(&i, none).nodes.len(), i.nodes.len());
        assert!(!open().any_state());
    }

    #[test]
    fn the_open_chips_show_the_open_states_only() {
        let mut i = input();
        i.nodes[0].state = State::Done;
        i.nodes[1].state = State::Backlog;
        i.nodes[2].state = State::Todo;
        let shown = by_state(&i, open());
        assert!(shown
            .nodes
            .iter()
            .all(|t| matches!(t.state, State::Todo | State::Backlog)));
        assert!(shown.nodes.iter().any(|t| t.state == State::Backlog));
    }

    #[test]
    fn a_job_is_shown_with_its_own_chip_and_with_no_chip_of_a_status() {
        let mut i = input();
        (i.nodes[0].kind, i.nodes[0].state) = (Kind::Job, State::Todo);
        let id = i.nodes[0].id;
        let shows_job = |chips: Chips| super::by_state(&i, chips).contains(&id);
        assert!(shows_job(Chips::default()));
        assert!(!shows_job(open()), "it is none of the open tasks");
        let job = Chips {
            job: true,
            ..Chips::default()
        };
        assert!(shows_job(job));
        // its card has the name and the colour of the type
        assert_eq!(i.nodes[0].status().0, "job");
        assert_eq!(Some(i.nodes[0].color()), Kind::Job.color());
    }

    #[test]
    fn the_trees_go_by_project_and_a_tree_is_of_the_project_most_of_its_tasks_have() {
        let task = |id: u64, p: &str| {
            format!(r#"{{"id":{id},"title":"t","state":"todo","projects":[{p}]}}"#)
        };
        let nodes = [
            task(1, r#""b""#),
            task(2, r#""a""#),
            task(3, r#""b""#),
            task(4, r#""a""#),
            task(5, r#""c""#),
            task(6, r#""b""#),
            task(7, ""),
        ];
        let json = format!(
            r#"{{"nodes":[{}],"edges":[[2,1],[3,2],[5,6]]}}"#,
            nodes.join(",")
        );
        let i: Input = serde_json::from_str(&json).unwrap();
        let trees: Vec<(String, Vec<u64>)> = forest(&i, |_| true)
            .into_iter()
            .map(|t| (t.project, t.ids))
            .collect();
        // 1, 2 and 3 are a tree of `b`; 5 and 6 are a tie: the first by name
        let want = [
            ("b", vec![1, 2, 3]),
            ("a", vec![4]),
            ("b", vec![5, 6]),
            ("", vec![7]),
        ];
        assert_eq!(trees, want.map(|(p, ids)| (p.to_string(), ids)));
        let ids: Vec<u64> = by_project(i).nodes.iter().map(|t| t.id).collect();
        // in `b` the tree of the root 5 is newer than the one of the root 3
        assert_eq!(ids, [7, 4, 5, 6, 1, 2, 3]);
    }

    #[test]
    fn the_root_of_a_tree_is_the_newest_of_the_tasks_nothing_blocks() {
        let mut i = input();
        i.nodes = (1..=9)
            .map(|id| Task {
                id,
                ..i.nodes[0].clone()
            })
            .collect();
        // 1 -> 5; 2 and 4 -> 6; 3 and 7 block each other, 7 -> 8; 9 blocks itself; 99 is no task
        i.edges = vec![
            (1, 5),
            (2, 6),
            (4, 6),
            (3, 7),
            (7, 3),
            (7, 8),
            (9, 9),
            (99, 1),
        ];
        let roots: Vec<(u64, u64)> = forest(&i, |_| true)
            .iter()
            .map(|t| (t.ids[0], t.root))
            .collect();
        assert_eq!(roots, [(1, 1), (2, 4), (3, 8), (9, 9)]);
    }

    #[test]
    fn trees_are_counted_for_the_tasks_held() {
        // 1 - 2 - 3 is a chain (the edge to 99 is unknown), so one tree
        assert_eq!(trees(&input()), 1);
        // without the middle task the two ends are two trees
        assert_eq!(trees(&only(&input(), &HashSet::from([1, 3]))), 2);
        assert_eq!(trees(&Input::default()), 0);
    }

    #[test]
    fn the_type_is_a_mark_beside_every_status_and_a_filter_of_its_own() {
        let i: Input = serde_json::from_str(
            r#"{"nodes":[{"id":1,"title":"a","state":"todo","type":"bug"},
                {"id":2,"title":"b","state":"done","type":"bug"},
                {"id":3,"title":"c","state":"inprogress","type":"bug"},
                {"id":4,"title":"d","state":"done"},
                {"id":5,"title":"e","state":"todo","type":"question"}]}"#,
        )
        .unwrap();
        for t in &i.nodes[..3] {
            assert_eq!(label(t, 64), format!("{}  · bug\n{}", utc(t.id), t.title));
            // the colour of the card is the one of the status
            assert_eq!(t.status(), (t.state.name(), t.state.color()));
        }
        assert_eq!(label(&i.nodes[3], 64), "1970-01-01 00:00 UTC\nd");
        assert_eq!(Kind::of_mark("bug"), Some(Kind::Bug));
        assert_eq!(Kind::of_mark("blocked"), None);
        let ids = |chips: Chips| {
            let mut ids: Vec<u64> = super::by_state(&i, chips).into_iter().collect();
            ids.sort();
            ids
        };
        let bug = Chips {
            bug: true,
            ..Chips::default()
        };
        // the type alone: open and closed
        assert_eq!(ids(bug), [1, 2, 3]);
        // both rows narrow, the chips of one row add up
        let done = |c: Chips| Chips { done: true, ..c };
        // the plain tasks have a chip too, alone and with another type
        let task = Chips {
            task: true,
            ..Chips::default()
        };
        assert!(task.shows(State::Todo, Kind::Task) && done(task).shows(State::Done, Kind::Task));
        assert!(!task.shows(State::Todo, Kind::Bug) && !task.shows(State::Todo, Kind::Job));
        let both = Chips { task: true, ..bug };
        assert!(both.shows(State::Todo, Kind::Task) && both.shows(State::Todo, Kind::Bug));
        assert!(!both.shows(State::Todo, Kind::Question));
        assert_eq!(ids(done(bug)), [2]);
        assert_eq!(ids(done(Chips::default())), [2, 4]);
        let either = Chips {
            question: true,
            ..bug
        };
        assert_eq!(ids(either), [1, 2, 3, 5]);
        let todo = Chips {
            todo: true,
            ..either
        };
        assert_eq!(ids(todo), [1, 5]);
        assert_eq!(ids(Chips::default()), [1, 2, 3, 4, 5]);
    }

    #[test]
    fn in_progress_is_a_state_of_the_ui_with_its_own_chip_colour_and_session() {
        let i: Input = serde_json::from_str(
            r#"{"nodes":[
                {"id":1,"title":"held","state":"inprogress","locked":true,"session":"u-1","resume":"tf resume u-1"},
                {"id":2,"title":"free","state":"todo"}]}"#,
        )
        .unwrap();
        let held = &i.nodes[0];
        assert_eq!(
            (held.state, held.state.name()),
            (State::InProgress, "in progress")
        );
        assert_eq!(
            (held.session.as_str(), i.nodes[1].session.as_str()),
            ("u-1", "")
        );
        assert_ne!(State::InProgress.color(), State::Todo.color());
        assert!(
            label(held, 40).starts_with(&format!("{}\n", utc(1))),
            "the colour says it, no word does"
        );
        // its chip lets it through, and only it; with no state chip every state passes
        let chips = Chips {
            in_progress: true,
            ..Chips::default()
        };
        let kept = by_state(&i, chips);
        assert_eq!(kept.nodes.iter().map(|t| t.id).collect::<Vec<_>>(), [1]);
        let todo = Chips {
            todo: true,
            ..Chips::default()
        };
        assert_eq!(
            by_state(&i, todo)
                .nodes
                .iter()
                .map(|t| t.id)
                .collect::<Vec<_>>(),
            [2]
        );
    }

    #[test]
    fn the_priority_is_a_row_of_chips_and_the_first_chip_of_a_card() {
        let mut i = input();
        i.nodes.truncate(3);
        i.nodes[0].priority = Some(Priority::High);
        i.nodes[0].tags = vec!["t".into()];
        i.nodes[1].priority = None;
        i.nodes[2].priority = Some(Priority::Low);
        i.nodes[2].tags.clear();
        let ids: Vec<u64> = i.nodes.iter().map(|t| t.id).collect();
        let of = |chips: Chips| {
            let found = super::by_state(&i, chips);
            let on = ids.iter().map(|id| found.contains(id));
            on.collect::<Vec<bool>>()
        };
        let none = Chips::default();
        assert_eq!(of(none), [true; 3]);
        assert_eq!(of(Chips { high: true, ..none }), [true, false, false]);
        let medium = Chips {
            medium: true,
            ..none
        };
        assert_eq!(of(medium), [false, true, false]);
        let two = Chips {
            high: true,
            low: true,
            ..none
        };
        assert_eq!(of(two), [true, false, true]);
        assert!(label(&i.nodes[0], 64).ends_with("\n+high t"));
        assert!(label(&i.nodes[2], 64).ends_with("\n+low"));
        assert_eq!(Priority::of_mark("+low"), Some(Priority::Low));
        assert_eq!(Priority::of_mark("low"), None);
        let one = r#"{"id":1,"title":"a","state":"todo","priority":"high"}"#;
        let t: Task = serde_json::from_str(one).unwrap();
        assert_eq!(t.priority, Some(Priority::High));
    }

    #[test]
    fn every_state_and_type_has_a_colour_of_its_own() {
        // no two of them share a colour
        let states = [
            State::Draft,
            State::Todo,
            State::Backlog,
            State::Done,
            State::Rip,
            State::InProgress,
            State::Planning,
            State::Planned,
        ];
        let mut all = states.map(|s| (s.name(), s.color())).to_vec();
        let kinds = [Kind::Bug, Kind::Question, Kind::Job];
        all.extend(kinds.map(|k| (k.name(), k.color().unwrap())));
        for (n, a) in all.iter().enumerate() {
            for b in &all[n + 1..] {
                assert_ne!(a.1, b.1, "{} {}", a.0, b.0);
            }
            // gold is the border of the focus only
            assert_ne!(a.1, theme::colors().gold, "{}", a.0);
        }
        for m in [Mode::Planning, Mode::Ready, Mode::Implementing] {
            assert_ne!(m.color(), theme::colors().gold, "{m:?}");
        }
    }

    #[test]
    fn the_draft_chip_hides_the_drafts_and_the_todo_chip_keeps_the_todo() {
        let mut i = input();
        i.nodes[0].state = State::Draft;
        i.nodes[1].state = State::Todo;
        let off = Chips {
            draft: false,
            ..open()
        };
        let kept = by_state(&i, off);
        assert!(kept.nodes.iter().all(|t| t.state != State::Draft));
        assert!(kept.nodes.iter().any(|t| t.state == State::Todo));
        assert!(by_state(&i, open())
            .nodes
            .iter()
            .any(|t| t.state == State::Draft));
    }

    #[test]
    fn a_bridge_joins_what_only_folded_tasks_join() {
        let input = |edges: &str| -> Input {
            let nodes: Vec<String> = (1..=6)
                .map(|i| format!(r#"{{"id":{i},"title":"t","state":"todo"}}"#))
                .collect();
            let nodes = nodes.join(",");
            serde_json::from_str(&format!(r#"{{"nodes":[{nodes}],"edges":{edges}}}"#)).unwrap()
        };
        let of = |i: &Input, shown: &[u64]| bridges(i, &shown.iter().copied().collect());
        let chain = input("[[1,2],[2,3],[3,4],[4,5]]");
        assert_eq!(of(&chain, &[1, 2, 3, 4, 5]), []);
        assert_eq!(of(&chain, &[1, 5]), [(1, 5)]);
        assert_eq!(of(&chain, &[1, 3, 5]), [(1, 3), (3, 5)], "none from 1 to 5");
        assert_eq!(between(&chain, 1, 5), BTreeSet::from([2, 3, 4]));
        // two ways that rejoin are one bridge
        let fork = input("[[1,2],[1,3],[2,4],[3,4],[2,5]]");
        assert_eq!(of(&fork, &[1, 4, 5]), [(1, 4), (1, 5)]);
        assert_eq!(between(&fork, 1, 4), BTreeSet::from([2, 3]));
        // a link beside the way is enough, and a circle ends
        assert_eq!(of(&input("[[1,2],[2,3],[1,3]]"), &[1, 3]), []);
        assert_eq!(of(&input("[[1,2],[2,3],[3,2]]"), &[1]), []);
        // a half has no cause
        let mut caused = input("[[1,2]]");
        caused.causes.push((3, 2));
        assert_eq!(half(&caused, 2, Side::Left), BTreeSet::from([1]));
    }

    #[test]
    fn the_cones_have_every_generation_each_way_from_every_start() {
        let mut i = input();
        // 1 -> 2 -> 3 -> 4 -> 5, and 6 -> 3; 7 is alone; 99 is not a task
        i.edges = vec![(1, 2), (2, 3), (3, 4), (4, 5), (6, 3), (5, 99)];
        i.nodes = (1..=7)
            .map(|id| Task {
                id,
                ..i.nodes[0].clone()
            })
            .collect();
        assert_eq!(cone(&i, 3), HashSet::from([1, 2, 3, 4, 5, 6]));
        // it goes one way at a time: 6 blocks 3, and is in no cone of 2
        assert_eq!(cone(&i, 2), HashSet::from([1, 2, 3, 4, 5]));
        assert_eq!(cone(&i, 7), HashSet::from([7]));
        assert!(cone(&i, 98).is_empty(), "a task that is not there");
        // of several it is the union, also when one is in the cone of another
        let of = |ids: &[u64]| cones(&i, &ids.iter().copied().collect());
        assert_eq!(of(&[1, 6, 7]), HashSet::from([1, 2, 3, 4, 5, 6, 7]));
        assert_eq!(of(&[1, 2]), &cone(&i, 1) | &cone(&i, 2));
    }

    #[test]
    fn a_card_is_in_one_of_four_states_and_the_first_that_fits_wins() {
        let picks = BTreeSet::from([2]);
        let lit = HashSet::from([2, 3]);
        // the focused task is the selection too: focused wins
        assert_eq!(
            look(2, &BTreeSet::from([2]), &picks, Some(&lit)),
            Look::Focused
        );
        assert_eq!(
            look(2, &BTreeSet::new(), &picks, Some(&lit)),
            Look::Selected
        );
        assert_eq!(look(3, &BTreeSet::from([2]), &picks, Some(&lit)), Look::Lit);
        assert_eq!(
            look(4, &BTreeSet::from([2]), &picks, Some(&lit)),
            Look::Faded
        );
        // a picked task is never faded, whatever is lit
        assert_eq!(
            look(2, &BTreeSet::new(), &picks, Some(&HashSet::new())),
            Look::Selected
        );
        // nothing asks for a fade: every task is lit; an empty lit set fades all
        assert_eq!(look(4, &BTreeSet::new(), &BTreeSet::new(), None), Look::Lit);
        assert_eq!(
            look(4, &BTreeSet::new(), &BTreeSet::new(), Some(&HashSet::new())),
            Look::Faded
        );
    }

    #[test]
    fn the_faded_cards_are_dimmed_and_the_picked_ones_are_marked() {
        fn node(g: &TaskGraph, id: u64) -> (Color32, bool) {
            let (_, n) = g.nodes_iter().find(|(_, n)| n.payload().0 == id).unwrap();
            (n.color().unwrap(), n.selected())
        }
        let i = input();
        let mut g = build(&i, TITLE_CHARS);
        let lit = HashSet::from([2]);
        paint(
            &mut g,
            &i,
            &BTreeSet::new(),
            &BTreeSet::from([3]),
            Some(&lit),
        );
        assert_eq!(node(&g, 2), (State::Todo.color(), false));
        assert_ne!(node(&g, 1).0, State::Done.color());
        // the picked task keeps its colour and has the mark
        assert_eq!(node(&g, 3), (i.nodes[2].color(), true));
        // with nothing to fade every card has its colour
        paint(&mut g, &i, &BTreeSet::new(), &BTreeSet::new(), None);
        assert_eq!(node(&g, 1), (State::Done.color(), false));
    }

    #[test]
    fn calls_that_do_the_same_are_one_line() {
        let call = |line: &str, what: &str| Call {
            line: line.into(),
            what: what.into(),
        };
        let of = Calls {
            calls: vec![call("tf a", "x"), call("tf b", "y"), call("tf a -v", "x")],
            ..Calls::default()
        };
        assert_eq!(of.what(), ["x  ×2", "y"]);
        assert_eq!(of.lines(), "tf a\ntf b\ntf a -v");
    }

    #[test]
    fn the_images_of_a_text_are_apart_from_it_but_in_a_code_block() {
        let (text, all) = images("why\n\n![a b](images/17-1.png)\n\nmore");
        assert_eq!(text, "why\n\n\nmore");
        assert_eq!(all, [("a b".to_string(), "17-1.png".to_string())]);
        for other in [
            "```\n![a](images/17-1.png)\n```",
            "![a](https://x.y/z.png)",
            "![a](images/../tf.md)",
            "see ![a](images/17-1.png)",
        ] {
            assert_eq!(images(other), (other.to_string(), vec![]));
        }
    }

    #[test]
    fn the_tabs_have_an_order_and_a_name_each() {
        let names = View::ALL.map(View::name);
        assert_eq!(names, ["tasks", "tags", "areas"]);
        assert!(View::ALL.iter().all(|v| View::named(v.name()) == Some(*v)));
        assert_eq!(View::named("tree"), None);
    }
}
