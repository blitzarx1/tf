//! The store of the ui: `$HOME/.tf/.tf.db`, a SQLite file. It holds the state of the ui
//! view only, which no `tf.md` has: the sessions and the agents the server started for them, the logs
//! of the sessions (`transcript`), the plans the owner saved, the layout the owner made on the
//! page with the custom base layers they saved there, and the last tasks that were typed on it and not created. It holds nothing about a task: the tasks of a saved plan are in `tf.md`, and the store has
//! the text of the plan and a mark of each. So deleting it loses the saved plans, the custom base layers, these unfinished texts and no task. The
//! server is its only writer.
//!
//! The layout goes in and out as lines of text, applied in order (the page has the same format in
//! `ui/src/layout.rs`): `view <view> <zoom> <pan x> <pan y>`, `card <view> <task> <x> <y>` and
//! `reset <view>`, which forgets the zoom, the pan and every place of a view; and `theme <name>`, the
//! theme of the page. A custom base layer is `base <id> <opened> <json>`, and `nobase <id>` deletes it: the store knows
//! no more of the json than that it is one.
//!
//! The tables are made when they are missing. There is no migration: when a version of tf changes
//! them, the file of the earlier version is deleted by hand.

use crate::progress::{Stage, Stay, Step, StepState};
use crate::transcript::{CodeUse, Entry, Kind, SkillUse, Usage};
use crate::ui::{HookText, Part, Queued, Run, RunState, Saved, Session, Status};
use rusqlite::{params, Connection};
use std::collections::BTreeMap;
use std::ops::Range;
use std::path::{Path, PathBuf};

const TABLES: &str = "
CREATE TABLE IF NOT EXISTS session (
    id    INTEGER PRIMARY KEY, -- a number of its own, one more than the one before (`State::next_id`)
    pos   INTEGER NOT NULL,    -- the place among the sessions, oldest first
    root  TEXT NOT NULL,       -- the home folder of the .tf the agent works in
    at    INTEGER NOT NULL,    -- the unix time of its last word
    ended INTEGER,             -- the unix time it ended; NULL while it runs
    run   INTEGER,             -- the agent the server started for it, if it did
    claude TEXT                -- the Claude Code session it works in (a UUID), if it is known
);
CREATE TABLE IF NOT EXISTS session_task (
    session INTEGER NOT NULL,
    pos     INTEGER NOT NULL,  -- the place in the plan
    task    INTEGER NOT NULL,
    status  TEXT NOT NULL,     -- pending, working, blocked, done
    PRIMARY KEY (session, pos)
);
CREATE TABLE IF NOT EXISTS saved (
    session INTEGER PRIMARY KEY, -- the session whose plan the owner saved
    text    TEXT NOT NULL       -- the plan (markdown)
);
CREATE TABLE IF NOT EXISTS saved_task (
    session INTEGER NOT NULL,
    pos     INTEGER NOT NULL,
    task    INTEGER NOT NULL,
    mark    TEXT NOT NULL,      -- the mark of its entry when the plan was saved (`Task::mark`)
    PRIMARY KEY (session, pos)
);
CREATE TABLE IF NOT EXISTS session_hook (
    session INTEGER NOT NULL,
    name    TEXT NOT NULL,      -- the session hook
    at      INTEGER NOT NULL,   -- the unix time of its last call
    text    TEXT NOT NULL,      -- its last answer
    failed  TEXT NOT NULL,      -- why the last call gave none; empty when it did
    PRIMARY KEY (session, name)
);
CREATE TABLE IF NOT EXISTS session_service (
    session  INTEGER NOT NULL,
    model    TEXT NOT NULL,     -- a model the service calls of the session asked
    secs     INTEGER NOT NULL,  -- the sums of its calls: the time, the tokens and the cost, as in `usage`
    fresh    INTEGER NOT NULL,
    cached   INTEGER NOT NULL,
    out      INTEGER NOT NULL,
    cost     INTEGER NOT NULL,
    unpriced INTEGER NOT NULL,  -- how many of them have no known price
    PRIMARY KEY (session, model)
);
CREATE TABLE IF NOT EXISTS session_part (
    session INTEGER NOT NULL,   -- a session that ran again after its end
    pos     INTEGER NOT NULL,   -- which run of it, the first is 0
    first   INTEGER NOT NULL,   -- the places of that run in the log of its Claude Code session
    last    INTEGER NOT NULL,
    ended   INTEGER NOT NULL,   -- the unix time that run ended
    again   INTEGER NOT NULL,   -- the unix time the next one started
    tasks   INTEGER NOT NULL,   -- how many of its tasks were done then
    PRIMARY KEY (session, pos)
);
CREATE TABLE IF NOT EXISTS session_title (
    session INTEGER PRIMARY KEY, -- a session the hook `title` named
    title   TEXT NOT NULL,
    summary TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS session_final (
    session INTEGER PRIMARY KEY -- a session that does what the owner chose as its end
);
CREATE TABLE IF NOT EXISTS run (
    n      INTEGER PRIMARY KEY, -- the number of the run: the unix time of its start
    agent  TEXT NOT NULL,
    state  TEXT NOT NULL,       -- planning, plan ready, resumed, failed
    log    TEXT NOT NULL,       -- the file of its output
    note   TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS run_model (
    n     INTEGER PRIMARY KEY,  -- the run
    model TEXT NOT NULL         -- the id of the model it was started with
);
CREATE TABLE IF NOT EXISTS session_talk (
    session INTEGER NOT NULL,   -- a session that ran again
    pos     INTEGER NOT NULL,   -- the run of `session_part`
    claude  TEXT NOT NULL,      -- the Claude Code session that run was in
    PRIMARY KEY (session, pos)
);
CREATE TABLE IF NOT EXISTS session_free (
    session INTEGER PRIMARY KEY -- a session the owner ended: its open tasks are attached to it no more
);
CREATE TABLE IF NOT EXISTS session_left (
    session INTEGER NOT NULL,   -- a session whose agent failed, or that works after one that did
    pos     INTEGER NOT NULL,
    text    TEXT NOT NULL,      -- 0: why it failed; then a line for each repository, with what is there
    PRIMARY KEY (session, pos)
);
CREATE TABLE IF NOT EXISTS session_talked (
    session INTEGER PRIMARY KEY, -- an ended session in whose conversation the owner went on talking
    at      INTEGER NOT NULL     -- a moment before their last words there
);
CREATE TABLE IF NOT EXISTS session_queue (
    session INTEGER PRIMARY KEY, -- a saved plan that starts by itself
    place   INTEGER NOT NULL,    -- the lower one of a project is first
    model   TEXT NOT NULL,
    goes_on INTEGER NOT NULL     -- 1: in the conversation that made the plan
);
CREATE TABLE IF NOT EXISTS session_stage (
    session INTEGER NOT NULL,
    stage   TEXT NOT NULL,      -- groom, plan, implement, finalize
    task    INTEGER NOT NULL,   -- a task that was in it; 0 for the session itself
    at      INTEGER NOT NULL,   -- the unix time it began, the last time
    ended   INTEGER,            -- the unix time it ended; NULL while it goes on
    done    INTEGER NOT NULL,   -- 1 when it was finished once
    secs    INTEGER NOT NULL,   -- the time its service calls took
    PRIMARY KEY (session, stage, task)
);
CREATE TABLE IF NOT EXISTS session_step (
    session INTEGER NOT NULL,
    pos     INTEGER NOT NULL,   -- the place in the plan, the first is 0
    text    TEXT NOT NULL,
    tasks   TEXT NOT NULL,      -- the ids of its tasks, with a space between them
    state   TEXT NOT NULL,      -- todo, now, done
    PRIMARY KEY (session, pos)
);
CREATE TABLE IF NOT EXISTS view (
    name  TEXT PRIMARY KEY,     -- the tab of the page: tasks, tags, areas
    zoom  REAL NOT NULL,
    pan_x REAL NOT NULL,
    pan_y REAL NOT NULL
);
CREATE TABLE IF NOT EXISTS card (
    view TEXT NOT NULL,
    task INTEGER NOT NULL,
    x    REAL NOT NULL,         -- the centre of the card, in the units of the canvas
    y    REAL NOT NULL,
    PRIMARY KEY (view, task)
);
CREATE TABLE IF NOT EXISTS theme (
    one  INTEGER PRIMARY KEY CHECK (one = 1), -- the page has one theme
    name TEXT NOT NULL          -- dark, light
);
CREATE TABLE IF NOT EXISTS base_layer (
    id     INTEGER PRIMARY KEY, -- a custom base layer that the owner saved on the page
    opened INTEGER NOT NULL,    -- the one with the largest was opened last
    body   TEXT NOT NULL        -- its name and what it is made of, as the JSON of the page
);
CREATE TABLE IF NOT EXISTS new_draft (
    key  INTEGER PRIMARY KEY,   -- a task that was typed in the window of the page and is not created
    pos  INTEGER NOT NULL,      -- the place in the stack, the largest is the top
    head TEXT NOT NULL          -- what was typed, as the JSON of the page
);
CREATE TABLE IF NOT EXISTS new_draft_image (
    draft INTEGER NOT NULL,
    pos   INTEGER NOT NULL,
    bytes BLOB NOT NULL,        -- its name and its size are in the head
    PRIMARY KEY (draft, pos)
);
CREATE TABLE IF NOT EXISTS log (
    claude TEXT NOT NULL,       -- the Claude Code session
    pos    INTEGER NOT NULL,    -- the place in its transcript
    at     INTEGER NOT NULL,    -- the unix time it was said
    kind   TEXT NOT NULL,       -- owner, agent, answer, plan, tf
    head   TEXT NOT NULL,       -- the question of an answer, the decision on a plan, a command
    text   TEXT NOT NULL,
    PRIMARY KEY (claude, pos)
);
CREATE TABLE IF NOT EXISTS usage (
    claude   TEXT NOT NULL,     -- the Claude Code session
    id       TEXT NOT NULL,     -- the answer of the model
    pos      INTEGER NOT NULL,  -- the place in the transcript, as in the log
    planning INTEGER NOT NULL,  -- 1 in plan mode, else 0
    secs     INTEGER NOT NULL,  -- the time the agent worked for it
    fresh    INTEGER NOT NULL,  -- the tokens: the new input, the input from the cache, the output
    cached   INTEGER NOT NULL,
    out      INTEGER NOT NULL,
    model    TEXT,              -- the short name of the model; NULL when it is not known
    cost     INTEGER,           -- in nano-dollars; NULL when the model has no known price
    PRIMARY KEY (claude, id)
);
CREATE TABLE IF NOT EXISTS usage_skill (
    claude TEXT NOT NULL,       -- the Claude Code session
    id     TEXT NOT NULL,       -- the answer of the model, as in `usage`
    pos    INTEGER NOT NULL,
    skill  TEXT NOT NULL,       -- the skill that was loaded last; empty for none
    PRIMARY KEY (claude, id)
);
CREATE TABLE IF NOT EXISTS code_use (
    claude  TEXT NOT NULL,      -- the Claude Code session
    id      TEXT NOT NULL,      -- the call of `tf code`
    pos     INTEGER NOT NULL,   -- the place in the transcript, as in the log
    command TEXT NOT NULL,
    secs    INTEGER NOT NULL,
    size    INTEGER NOT NULL,   -- the characters of its output
    PRIMARY KEY (claude, id)
);
CREATE TABLE IF NOT EXISTS skill_use (
    claude TEXT NOT NULL,       -- the Claude Code session
    id     TEXT NOT NULL,       -- the call that loaded it, or the command of the owner
    pos    INTEGER NOT NULL,    -- the place in the transcript, as in the log
    skill  TEXT NOT NULL,
    PRIMARY KEY (claude, id)
);
";

/// A change of the layout: a line of the format.
#[derive(Debug, PartialEq)]
enum Change<'a> {
    View(&'a str, [f64; 3]),
    Card(&'a str, u64, [f64; 2]),
    Reset(&'a str),
    Theme(&'a str),
    Base(i64, i64, &'a str),
    NoBase(i64),
}

/// The change the line says, or what is wrong with it.
fn change(line: &str) -> Result<Change<'_>, String> {
    let bad = || format!("not a line of a layout: `{line}`");
    let w: Vec<&str> = line.split_whitespace().collect();
    // the name of a view is a short lowercase word: the page names its tabs, the store keeps any
    let id = |s: &str| s.parse::<i64>().map_err(|_| bad());
    let view = |s: &'_ str| {
        let ok = !s.is_empty() && s.len() <= 16 && s.bytes().all(|b| b.is_ascii_lowercase());
        ok.then_some(()).ok_or_else(bad)
    };
    let num = |s: &str| {
        let n = s.parse::<f64>().ok().filter(|n| n.is_finite());
        n.ok_or_else(bad)
    };
    match w.as_slice() {
        ["view", v, zoom, x, y] => {
            view(v)?;
            Ok(Change::View(v, [num(zoom)?, num(x)?, num(y)?]))
        }
        ["card", v, id, x, y] => {
            view(v)?;
            let id = id.parse::<u64>().map_err(|_| bad())?;
            Ok(Change::Card(v, id, [num(x)?, num(y)?]))
        }
        ["reset", v] => {
            view(v)?;
            Ok(Change::Reset(v))
        }
        ["theme", name @ ("dark" | "light")] => Ok(Change::Theme(name)),
        // the json is the rest of the line, with its spaces as they are
        ["base", n, opened, ..] => {
            let body = line.splitn(4, ' ').nth(3).ok_or_else(bad)?;
            serde_json::from_str::<serde_json::Value>(body).map_err(|_| bad())?;
            Ok(Change::Base(id(n)?, id(opened)?, body))
        }
        ["nobase", n] => Ok(Change::NoBase(id(n)?)),
        _ => Err(bad()),
    }
}

/// The file of the store of the home `home`.
pub fn file(home: &Path) -> PathBuf {
    home.join(".tf").join(".tf.db")
}

/// How many unfinished new tasks are kept.
pub const DRAFTS: usize = 5;

/// The end of every log: the biggest place the file can hold.
pub const END: u64 = i64::MAX as u64;

/// What the answers of one model used, as sums.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Spent {
    /// The short name of the model; empty when it is not known.
    pub model: String,
    pub secs: u64,
    pub fresh: u64,
    pub cached: u64,
    pub out: u64,
    /// In nano-dollars, without the `unpriced` answers: the price of their model is not known.
    pub cost: u64,
    pub unpriced: u64,
}

/// The sums of several runs of a session as one: a row for each model, by its name.
pub fn sum<'a>(rows: impl Iterator<Item = &'a Spent>) -> Vec<Spent> {
    let mut all: BTreeMap<&str, Spent> = BTreeMap::new();
    for r in rows {
        let of = all.entry(&r.model).or_default();
        *of = Spent {
            model: r.model.clone(),
            secs: of.secs + r.secs,
            fresh: of.fresh + r.fresh,
            cached: of.cached + r.cached,
            out: of.out + r.out,
            cost: of.cost + r.cost,
            unpriced: of.unpriced + r.unpriced,
        };
    }
    all.into_values().collect()
}

/// What was done while a skill was the one that was loaded last.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Skilled {
    /// Its name; empty for the answers of no skill.
    pub skill: String,
    /// How often it was called, typed or read.
    pub uses: u64,
    /// One of the custom skills of tf (`skills`).
    pub custom: bool,
    /// The sums of every model; the name of the model is empty.
    pub spent: Spent,
}

/// The rows of several runs as one for each skill: the dearest first, the answers of no skill last.
pub fn by_skill(rows: impl Iterator<Item = Skilled>) -> Vec<Skilled> {
    let mut all: BTreeMap<String, Skilled> = BTreeMap::new();
    for r in rows {
        let of = all.entry(r.skill.clone()).or_default();
        *of = Skilled {
            uses: of.uses + r.uses,
            custom: false,
            spent: sum([&of.spent, &r.spent].into_iter()).remove(0),
            skill: r.skill,
        };
    }
    let mut all: Vec<Skilled> = all.into_values().collect();
    all.sort_by_key(|s| (s.skill.is_empty(), std::cmp::Reverse(s.spent.cost)));
    all
}

/// The questions of a session to the index of the code with one command: how many, their seconds, and the
/// characters of their output.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Indexed {
    pub command: String,
    pub uses: u64,
    pub secs: u64,
    pub size: u64,
}

/// The rows of several runs as one for each command: the one that gave the most to read first.
pub fn by_command(rows: impl Iterator<Item = Indexed>) -> Vec<Indexed> {
    let mut all: BTreeMap<String, Indexed> = BTreeMap::new();
    for r in rows {
        let of = all.entry(r.command.clone()).or_default();
        *of = Indexed {
            uses: of.uses + r.uses,
            secs: of.secs + r.secs,
            size: of.size + r.size,
            command: r.command,
        };
    }
    let mut all: Vec<Indexed> = all.into_values().collect();
    all.sort_by_key(|a| std::cmp::Reverse(a.size));
    all
}

pub struct Store {
    db: Connection,
}

/// A file path as the text the store keeps.
fn text(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

impl Store {
    /// Opens the store in the file `path`, which is created with its tables when it is missing.
    pub fn open(path: &Path) -> Result<Store, String> {
        let said = |e: rusqlite::Error| format!("{}: {e}", path.display());
        let db = Connection::open(path).map_err(said)?;
        db.execute_batch(TABLES).map_err(said)?;
        Ok(Store { db })
    }

    /// The sessions, oldest first, and the agents the server started, oldest first.
    pub fn sessions(&self) -> Result<(Vec<Session>, Vec<Run>), String> {
        self.read().map_err(|e| format!("the store: {e}"))
    }

    fn read(&self) -> rusqlite::Result<(Vec<Session>, Vec<Run>)> {
        let mut tasks = self
            .db
            .prepare("SELECT task, status FROM session_task WHERE session = ?1 ORDER BY pos")?;
        let mut texts = self
            .db
            .prepare("SELECT text FROM saved WHERE session = ?1")?;
        let mut marks = self
            .db
            .prepare("SELECT task, mark FROM saved_task WHERE session = ?1 ORDER BY pos")?;
        let mut hooks = self.db.prepare(
            "SELECT name, at, text, failed FROM session_hook WHERE session = ?1 ORDER BY rowid",
        )?;
        let mut parts = self.db.prepare(
            "SELECT first, last, ended, again, tasks, coalesce(claude, '') FROM session_part LEFT JOIN session_talk USING (session, pos) WHERE session = ?1 ORDER BY pos",
        )?;
        let mut service = self.db.prepare(
            "SELECT model, secs, fresh, cached, out, cost, unpriced FROM session_service WHERE session = ?1 ORDER BY model",
        )?;
        let mut titles = self
            .db
            .prepare("SELECT title, summary FROM session_title WHERE session = ?1")?;
        let mut free = self
            .db
            .prepare("SELECT 1 FROM session_free WHERE session = ?1")?;
        let mut stays = self.db.prepare(
            "SELECT stage, task, at, ended, done, secs FROM session_stage WHERE session = ?1 ORDER BY rowid",
        )?;
        let mut steps = self.db.prepare(
            "SELECT text, tasks, state FROM session_step WHERE session = ?1 ORDER BY pos",
        )?;
        let mut left = self
            .db
            .prepare("SELECT text FROM session_left WHERE session = ?1 ORDER BY pos")?;
        let mut talked = self
            .db
            .prepare("SELECT at FROM session_talked WHERE session = ?1")?;
        let mut queue = self
            .db
            .prepare("SELECT place, model, goes_on FROM session_queue WHERE session = ?1")?;
        let mut finals = self
            .db
            .prepare("SELECT 1 FROM session_final WHERE session = ?1")?;
        let mut rows = self
            .db
            .prepare("SELECT id, root, at, ended, run, claude FROM session ORDER BY pos")?;
        let rows = rows.query_map([], |r| {
            Ok(Session {
                id: r.get::<_, i64>(0)? as u64,
                root: PathBuf::from(r.get::<_, String>(1)?),
                at: r.get::<_, i64>(2)? as u64,
                ended: r.get::<_, Option<i64>>(3)?.map(|t| t as u64),
                run: r.get::<_, Option<i64>>(4)?.map(|n| n as u64),
                claude: r.get(5)?,
                ..Session::default()
            })
        })?;
        let mut sessions = Vec::new();
        for s in rows {
            let mut s = s?;
            let of = tasks.query_map([s.id as i64], |r| {
                Ok((r.get::<_, i64>(0)? as u64, r.get::<_, String>(1)?))
            })?;
            for t in of {
                let (task, status) = t?;
                // a status this version does not know is a task that waits
                s.tasks
                    .push((task, Status::named(&status).unwrap_or(Status::Pending)));
            }
            let of = hooks.query_map([s.id as i64], |r| {
                Ok(HookText {
                    name: r.get(0)?,
                    at: r.get::<_, i64>(1)? as u64,
                    text: r.get(2)?,
                    failed: r.get(3)?,
                })
            })?;
            s.hooks = of.collect::<rusqlite::Result<_>>()?;
            let of = parts.query_map([s.id as i64], |r| {
                let n = |i| r.get::<_, i64>(i).map(|n| n as u64);
                Ok(Part {
                    first: n(0)?,
                    last: n(1)?,
                    ended: n(2)?,
                    again: n(3)?,
                    done: n(4)? as usize,
                    claude: r.get(5)?,
                })
            })?;
            s.parts = of.collect::<rusqlite::Result<_>>()?;
            let of = service.query_map([s.id as i64], |r| {
                let n = |i| r.get::<_, i64>(i).map(|n| n as u64);
                Ok(Spent {
                    model: r.get(0)?,
                    secs: n(1)?,
                    fresh: n(2)?,
                    cached: n(3)?,
                    out: n(4)?,
                    cost: n(5)?,
                    unpriced: n(6)?,
                })
            })?;
            s.service = of.collect::<rusqlite::Result<_>>()?;
            let of = titles.query_map([s.id as i64], |r| Ok((r.get(0)?, r.get(1)?)))?;
            for t in of {
                (s.title, s.summary) = t?;
            }
            let of = stays.query_map([s.id as i64], |r| {
                let n = |i| r.get::<_, i64>(i).map(|n| n as u64);
                // a stage this version does not know is left out
                let stage = Stage::named(&r.get::<_, String>(0)?);
                Ok(stage.zip(Some(Stay {
                    stage: Stage::Groom,
                    task: n(1)?,
                    at: n(2)?,
                    end: r.get::<_, Option<i64>>(3)?.map(|t| t as u64),
                    done: r.get(4)?,
                    secs: n(5)?,
                })))
            })?;
            for x in of {
                s.stays
                    .extend(x?.map(|(stage, stay)| Stay { stage, ..stay }));
            }
            let of = steps.query_map([s.id as i64], |r| {
                let tasks: String = r.get(1)?;
                Ok(Step {
                    text: r.get(0)?,
                    tasks: tasks
                        .split_whitespace()
                        .filter_map(|t| t.parse().ok())
                        .collect(),
                    state: StepState::named(&r.get::<_, String>(2)?),
                })
            })?;
            s.steps = of.collect::<rusqlite::Result<_>>()?;
            s.free = free.exists([s.id as i64])?;
            s.finalizing = finals.exists([s.id as i64])?;
            let mut at = talked.query_map([s.id as i64], |r| r.get::<_, i64>(0))?;
            s.talked = at.next().transpose()?.map(|t| t as u64);
            let mut of = queue.query_map([s.id as i64], |r| {
                Ok(Queued {
                    place: r.get::<_, i64>(0)? as u64,
                    model: r.get(1)?,
                    on: r.get(2)?,
                    waits: String::new(),
                })
            })?;
            s.queued = of.next().transpose()?;
            let of = left.query_map([s.id as i64], |r| r.get(0))?;
            s.left = of.collect::<rusqlite::Result<_>>()?;
            let of = texts.query_map([s.id as i64], |r| r.get::<_, String>(0))?;
            if let Some(text) = of.last() {
                let of = marks.query_map([s.id as i64], |r| {
                    Ok((r.get::<_, i64>(0)? as u64, r.get::<_, String>(1)?))
                })?;
                s.saved = Some(Saved {
                    text: text?,
                    marks: of.collect::<rusqlite::Result<_>>()?,
                });
            }
            sessions.push(s);
        }
        let mut rows = self
            .db
            .prepare("SELECT run.n, agent, state, log, note, coalesce(model, '') FROM run LEFT JOIN run_model ON run_model.n = run.n ORDER BY run.n")?;
        let rows = rows.query_map([], |r| {
            Ok(Run {
                n: r.get::<_, i64>(0)? as u64,
                agent: r.get(1)?,
                // a state this version does not know is an agent nobody follows: failed
                state: RunState::named(&r.get::<_, String>(2)?).unwrap_or(RunState::Failed),
                log: PathBuf::from(r.get::<_, String>(3)?),
                note: r.get(4)?,
                model: r.get(5)?,
            })
        })?;
        let runs = rows.collect::<rusqlite::Result<Vec<Run>>>()?;
        Ok((sessions, runs))
    }

    /// Writes the sessions and the started agents in place of the stored ones, in one transaction:
    /// the file holds the old ones or the new ones, never a part of either.
    pub fn save_sessions(&mut self, sessions: &[Session], runs: &[Run]) -> Result<(), String> {
        self.write(sessions, runs)
            .map_err(|e| format!("the store: {e}"))
    }

    fn write(&mut self, sessions: &[Session], runs: &[Run]) -> rusqlite::Result<()> {
        let tx = self.db.transaction()?;
        tx.execute_batch(
            "DELETE FROM session; DELETE FROM session_task; DELETE FROM run;
             DELETE FROM saved; DELETE FROM saved_task; DELETE FROM session_hook; DELETE FROM session_title;
             DELETE FROM session_part; DELETE FROM session_final; DELETE FROM session_service;
             DELETE FROM session_talk; DELETE FROM session_free; DELETE FROM run_model;
             DELETE FROM session_stage; DELETE FROM session_step;
             DELETE FROM session_left;
             DELETE FROM session_talked;
             DELETE FROM session_queue;",
        )?;
        for (pos, s) in sessions.iter().enumerate() {
            tx.execute(
                "INSERT INTO session (id, pos, root, at, ended, run, claude) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    s.id as i64,
                    pos as i64,
                    text(&s.root),
                    s.at as i64,
                    s.ended.map(|t| t as i64),
                    s.run.map(|n| n as i64),
                    s.claude
                ],
            )?;
            for (at, (task, status)) in s.tasks.iter().enumerate() {
                tx.execute(
                    "INSERT INTO session_task (session, pos, task, status) VALUES (?1, ?2, ?3, ?4)",
                    params![s.id as i64, at as i64, *task as i64, status.name()],
                )?;
            }
            if !s.title.is_empty() {
                tx.execute(
                    "INSERT INTO session_title (session, title, summary) VALUES (?1, ?2, ?3)",
                    params![s.id as i64, s.title, s.summary],
                )?;
            }
            if s.free {
                tx.execute(
                    "INSERT INTO session_free (session) VALUES (?1)",
                    params![s.id as i64],
                )?;
            }
            if s.finalizing {
                tx.execute(
                    "INSERT INTO session_final (session) VALUES (?1)",
                    params![s.id as i64],
                )?;
            }
            if let Some(q) = &s.queued {
                tx.execute(
                    "INSERT INTO session_queue (session, place, model, goes_on) VALUES (?1, ?2, ?3, ?4)",
                    params![s.id as i64, q.place as i64, q.model, q.on],
                )?;
            }
            if let Some(at) = s.talked {
                tx.execute(
                    "INSERT INTO session_talked (session, at) VALUES (?1, ?2)",
                    params![s.id as i64, at as i64],
                )?;
            }
            for (at, line) in s.left.iter().enumerate() {
                tx.execute(
                    "INSERT INTO session_left (session, pos, text) VALUES (?1, ?2, ?3)",
                    params![s.id as i64, at as i64, line],
                )?;
            }
            for (at, p) in s.parts.iter().enumerate() {
                let n = [p.first, p.last, p.ended, p.again, p.done as u64].map(|n| n as i64);
                tx.execute(
                    "INSERT INTO session_part (session, pos, first, last, ended, again, tasks) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    params![s.id as i64, at as i64, n[0], n[1], n[2], n[3], n[4]],
                )?;
                tx.execute(
                    "INSERT INTO session_talk (session, pos, claude) VALUES (?1, ?2, ?3)",
                    params![s.id as i64, at as i64, p.claude],
                )?;
            }
            for r in &s.stays {
                tx.execute(
                    "INSERT INTO session_stage (session, stage, task, at, ended, done, secs) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    params![s.id as i64, r.stage.name(), r.task as i64, r.at as i64, r.end.map(|t| t as i64), r.done, r.secs as i64],
                )?;
            }
            for (at, x) in s.steps.iter().enumerate() {
                let tasks: Vec<String> = x.tasks.iter().map(u64::to_string).collect();
                tx.execute(
                    "INSERT INTO session_step (session, pos, text, tasks, state) VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![s.id as i64, at as i64, x.text, tasks.join(" "), x.state.name()],
                )?;
            }
            for u in &s.service {
                let n = [u.secs, u.fresh, u.cached, u.out, u.cost, u.unpriced].map(|n| n as i64);
                tx.execute(
                    "INSERT INTO session_service (session, model, secs, fresh, cached, out, cost, unpriced) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                    params![s.id as i64, u.model, n[0], n[1], n[2], n[3], n[4], n[5]],
                )?;
            }
            for h in &s.hooks {
                tx.execute(
                    "INSERT INTO session_hook (session, name, at, text, failed) VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![s.id as i64, h.name, h.at as i64, h.text, h.failed],
                )?;
            }
        }
        for (id, saved) in sessions
            .iter()
            .filter_map(|s| Some((s.id, s.saved.as_ref()?)))
        {
            tx.execute(
                "INSERT INTO saved (session, text) VALUES (?1, ?2)",
                params![id as i64, saved.text],
            )?;
            for (at, (task, mark)) in saved.marks.iter().enumerate() {
                tx.execute(
                    "INSERT INTO saved_task (session, pos, task, mark) VALUES (?1, ?2, ?3, ?4)",
                    params![id as i64, at as i64, *task as i64, mark],
                )?;
            }
        }
        for r in runs {
            tx.execute(
                "INSERT INTO run (n, agent, state, log, note) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![r.n as i64, r.agent, r.state.name(), text(&r.log), r.note],
            )?;
            tx.execute(
                "INSERT INTO run_model (n, model) VALUES (?1, ?2)",
                params![r.n as i64, r.model],
            )?;
        }
        tx.commit()
    }

    /// Keeps the entries of the log of the Claude Code session `claude`; one that is there already
    /// is written again.
    pub fn add_log(&mut self, claude: &str, entries: &[Entry]) -> Result<(), String> {
        let said = |e: rusqlite::Error| format!("the store: {e}");
        let tx = self.db.transaction().map_err(said)?;
        for e in entries {
            tx.execute(
                "INSERT OR REPLACE INTO log (claude, pos, at, kind, head, text) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![claude, e.pos as i64, e.at as i64, e.kind.name(), e.head, e.text],
            )
            .map_err(said)?;
        }
        tx.commit().map_err(said)
    }

    /// Keeps what the session `claude` used; an answer that is there already is written again.
    pub fn add_usage(&mut self, claude: &str, used: &[Usage]) -> Result<(), String> {
        let said = |e: rusqlite::Error| format!("the store: {e}");
        let tx = self.db.transaction().map_err(said)?;
        for u in used {
            let n = [u.pos, u.planning as u64, u.secs, u.fresh, u.cached, u.out].map(|n| n as i64);
            tx.execute(
                "INSERT OR REPLACE INTO usage (claude, id, pos, planning, secs, fresh, cached, out, model, cost) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![claude, u.id, n[0], n[1], n[2], n[3], n[4], n[5], u.model, u.cost.map(|c| c as i64)],
            )
            .map_err(said)?;
            tx.execute(
                "INSERT OR REPLACE INTO usage_skill (claude, id, pos, skill) VALUES (?1, ?2, ?3, ?4)",
                params![claude, u.id, n[0], u.skill],
            )
            .map_err(said)?;
        }
        tx.commit().map_err(said)
    }

    /// Keeps the skills the session `claude` used; one that is there already is written again.
    pub fn add_skills(&mut self, claude: &str, used: &[SkillUse]) -> Result<(), String> {
        let said = |e: rusqlite::Error| format!("the store: {e}");
        let tx = self.db.transaction().map_err(said)?;
        for u in used {
            tx.execute(
                "INSERT OR REPLACE INTO skill_use (claude, id, pos, skill) VALUES (?1, ?2, ?3, ?4)",
                params![claude, u.id, u.pos as i64, u.skill],
            )
            .map_err(said)?;
        }
        tx.commit().map_err(said)
    }

    /// Keeps the questions of the session `claude` to the index of the code, as `add_skills` does.
    pub fn add_code(&mut self, claude: &str, used: &[CodeUse]) -> Result<(), String> {
        let said = |e: rusqlite::Error| format!("the store: {e}");
        let tx = self.db.transaction().map_err(said)?;
        for u in used {
            let n = [u.pos, u.secs, u.size].map(|n| n as i64);
            tx.execute(
                "INSERT OR REPLACE INTO code_use (claude, id, pos, command, secs, size) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![claude, u.id, n[0], u.command, n[1], n[2]],
            )
            .map_err(said)?;
        }
        tx.commit().map_err(said)
    }

    /// The questions of `claude` to the index of the code in the places `span`, a row for each command.
    pub fn code(&self, claude: &str, span: &Range<u64>) -> Vec<Indexed> {
        let read = || -> rusqlite::Result<Vec<Indexed>> {
            let mut rows = self.db.prepare(
                "SELECT command, count(*), sum(secs), sum(size) FROM code_use WHERE claude = ?1 AND pos >= ?2 AND pos < ?3 GROUP BY command",
            )?;
            let rows =
                rows.query_map(params![claude, span.start as i64, span.end as i64], |r| {
                    let n = |i| r.get::<_, i64>(i).map(|n| n as u64);
                    Ok(Indexed {
                        command: r.get(0)?,
                        uses: n(1)?,
                        secs: n(2)?,
                        size: n(3)?,
                    })
                })?;
            rows.collect()
        };
        read().unwrap_or_default()
    }

    /// The skills of `claude` in the places `span`: the answers that are marked with each, and how often it
    /// was used. An answer of which no mark was kept is in none.
    pub fn skills(&self, claude: &str, span: &Range<u64>) -> Vec<Skilled> {
        let read = || -> rusqlite::Result<Vec<Skilled>> {
            let of = params![claude, span.start as i64, span.end as i64];
            let mut rows = self.db.prepare(
                "SELECT s.skill, total(secs), total(fresh), total(cached), total(out), total(cost), count(*) - count(cost) FROM usage u JOIN usage_skill s ON s.claude = u.claude AND s.id = u.id WHERE u.claude = ?1 AND u.pos >= ?2 AND u.pos < ?3 GROUP BY s.skill",
            )?;
            let spent = rows.query_map(of, |r| {
                let n = |i| r.get::<_, f64>(i).map(|n| n as u64);
                Ok(Skilled {
                    skill: r.get(0)?,
                    spent: Spent {
                        model: String::new(),
                        secs: n(1)?,
                        fresh: n(2)?,
                        cached: n(3)?,
                        out: n(4)?,
                        cost: n(5)?,
                        unpriced: r.get::<_, i64>(6)? as u64,
                    },
                    ..Skilled::default()
                })
            })?;
            let mut all = spent.collect::<rusqlite::Result<Vec<Skilled>>>()?;
            let mut rows = self.db.prepare(
                "SELECT skill, count(*) FROM skill_use WHERE claude = ?1 AND pos >= ?2 AND pos < ?3 GROUP BY skill",
            )?;
            let uses = rows.query_map(of, |r| {
                Ok(Skilled {
                    skill: r.get(0)?,
                    uses: r.get::<_, i64>(1)? as u64,
                    ..Skilled::default()
                })
            })?;
            all.extend(uses.collect::<rusqlite::Result<Vec<Skilled>>>()?);
            Ok(all)
        };
        read().unwrap_or_default()
    }

    /// What `claude` used in the places `span`, a sum for each model by its name: while it planned and
    /// while it implemented.
    pub fn usage(&self, claude: &str, span: &Range<u64>) -> [Vec<Spent>; 2] {
        let sums = |planning: bool| -> rusqlite::Result<Vec<Spent>> {
            let mut rows = self.db.prepare(
                "SELECT coalesce(model, '') AS name, total(secs), total(fresh), total(cached), total(out), total(cost), count(*) - count(cost) FROM usage WHERE claude = ?1 AND pos >= ?2 AND pos < ?3 AND planning = ?4 GROUP BY name ORDER BY name",
            )?;
            let of = params![claude, span.start as i64, span.end as i64, planning as i64];
            let rows = rows.query_map(of, |r| {
                let n = |i| r.get::<_, f64>(i).map(|n| n as u64);
                Ok(Spent {
                    model: r.get(0)?,
                    secs: n(1)?,
                    fresh: n(2)?,
                    cached: n(3)?,
                    out: n(4)?,
                    cost: n(5)?,
                    unpriced: r.get::<_, i64>(6)? as u64,
                })
            })?;
            rows.collect()
        };
        [true, false].map(|planning| sums(planning).unwrap_or_default())
    }

    /// How long the conversation `claude` is, in tokens: what its last answer read and wrote. An answer
    /// of a subagent has no time of its own, and stands behind the one of the conversation there.
    pub fn size(&self, claude: &str) -> Option<u64> {
        let sql = "SELECT fresh + cached + out AS size FROM usage WHERE claude = ?1 ORDER BY pos DESC, secs DESC, size DESC LIMIT 1";
        let size = self.db.query_row(sql, [claude], |r| r.get::<_, i64>(0));
        size.ok().map(|n| n as u64).filter(|n| *n > 0)
    }

    /// The place of the first entry that is kept of the log of `claude`.
    pub fn first_log(&self, claude: &str) -> Option<u64> {
        let sql = "SELECT min(pos) FROM log WHERE claude = ?1";
        let first = self.db.query_row(sql, [claude], |r| r.get(0));
        first.ok().flatten().map(|p: i64| p as u64)
    }

    /// The place of the last entry of the log of `claude`.
    pub fn last_log(&self, claude: &str) -> Option<u64> {
        let sql = "SELECT max(pos) FROM log WHERE claude = ?1";
        let last = self.db.query_row(sql, [claude], |r| r.get(0));
        last.ok().flatten().map(|p: i64| p as u64)
    }

    /// The place of the first message of the owner in the log of `claude` after the time `at`.
    pub fn owner_after(&self, claude: &str, at: u64) -> Option<u64> {
        let sql = "SELECT min(pos) FROM log WHERE claude = ?1 AND kind = 'owner' AND at > ?2";
        let pos = self
            .db
            .query_row(sql, params![claude, at as i64], |r| r.get(0));
        pos.ok().flatten().map(|p: i64| p as u64)
    }

    /// How many entries the log of `claude` has in the places `span`.
    pub fn count_log(&self, claude: &str, span: &Range<u64>) -> usize {
        let sql = "SELECT count(*) FROM log WHERE claude = ?1 AND pos >= ?2 AND pos < ?3";
        let span = params![claude, span.start as i64, span.end as i64];
        let n = self.db.query_row(sql, span, |r| r.get::<_, i64>(0));
        n.map_or(0, |n| n as usize)
    }

    /// The log of `claude` in the places `span`, in order.
    pub fn log(&self, claude: &str, span: &Range<u64>) -> Result<Vec<Entry>, String> {
        let read = || {
            let mut rows = self.db.prepare(
                "SELECT pos, at, kind, head, text FROM log WHERE claude = ?1 AND pos >= ?2 AND pos < ?3 ORDER BY pos",
            )?;
            let span = params![claude, span.start as i64, span.end as i64];
            let rows = rows.query_map(span, |r| {
                Ok(Entry {
                    pos: r.get::<_, i64>(0)? as u64,
                    at: r.get::<_, i64>(1)? as u64,
                    kind: Kind::named(&r.get::<_, String>(2)?).unwrap_or(Kind::Agent),
                    head: r.get(3)?,
                    text: r.get(4)?,
                })
            })?;
            rows.collect::<rusqlite::Result<Vec<Entry>>>()
        };
        read().map_err(|e| format!("the store: {e}"))
    }

    /// Forgets the log of `claude`, and what it used, in the places `span`.
    pub fn drop_log(&mut self, claude: &str, span: &Range<u64>) -> Result<(), String> {
        for table in ["log", "usage", "usage_skill", "skill_use", "code_use"] {
            let sql = format!("DELETE FROM {table} WHERE claude = ?1 AND pos >= ?2 AND pos < ?3");
            let span = params![claude, span.start as i64, span.end as i64];
            let done = self.db.execute(&sql, span);
            done.map_err(|e| format!("the store: {e}"))?;
        }
        Ok(())
    }

    /// Forgets the logs of the Claude Code sessions that are not in `keep`.
    pub fn keep_logs(&mut self, keep: &[String]) -> Result<(), String> {
        let read = || {
            let mut rows = self.db.prepare("SELECT DISTINCT claude FROM log")?;
            let rows = rows.query_map([], |r| r.get(0))?;
            rows.collect::<rusqlite::Result<Vec<String>>>()
        };
        let all = read().map_err(|e| format!("the store: {e}"))?;
        for c in all.iter().filter(|c| !keep.contains(c)) {
            self.drop_log(c, &(0..END))?;
        }
        Ok(())
    }

    /// The unfinished new tasks, the last one first: the key and the JSON of each, without the bytes of its images.
    pub fn drafts(&self) -> Result<Vec<(u64, String)>, String> {
        let read = || {
            let sql = "SELECT key, head FROM new_draft ORDER BY pos DESC";
            let mut rows = self.db.prepare(sql)?;
            let rows = rows.query_map([], |r| Ok((r.get::<_, i64>(0)? as u64, r.get(1)?)))?;
            rows.collect::<rusqlite::Result<_>>()
        };
        read().map_err(|e: rusqlite::Error| format!("the store: {e}"))
    }

    /// Puts an unfinished task on the top; the one of the same key is replaced, and only the last `DRAFTS` stay.
    pub fn keep_draft(&mut self, key: u64, head: &str, images: &[&[u8]]) -> Result<(), String> {
        let mut write = || {
            let tx = self.db.transaction()?;
            tx.execute(
                "INSERT OR REPLACE INTO new_draft (key, pos, head)
                 VALUES (?1, (SELECT COALESCE(MAX(pos), 0) + 1 FROM new_draft), ?2)",
                params![key as i64, head],
            )?;
            tx.execute("DELETE FROM new_draft_image WHERE draft = ?1", [key as i64])?;
            for (pos, bytes) in images.iter().enumerate() {
                tx.execute(
                    "INSERT INTO new_draft_image (draft, pos, bytes) VALUES (?1, ?2, ?3)",
                    params![key as i64, pos as i64, bytes],
                )?;
            }
            tx.execute(
                "DELETE FROM new_draft WHERE key NOT IN
                 (SELECT key FROM new_draft ORDER BY pos DESC LIMIT ?1)",
                [DRAFTS as i64],
            )?;
            tx.execute(
                "DELETE FROM new_draft_image WHERE draft NOT IN (SELECT key FROM new_draft)",
                [],
            )?;
            tx.commit()
        };
        write().map_err(|e: rusqlite::Error| format!("the store: {e}"))
    }

    /// The bytes of the images of an unfinished task, one after the other; None when it is gone.
    pub fn draft_images(&self, key: u64) -> Result<Option<Vec<u8>>, String> {
        let read = || {
            let sql = "SELECT 1 FROM new_draft WHERE key = ?1";
            if !self.db.prepare(sql)?.exists([key as i64])? {
                return Ok(None);
            }
            let sql = "SELECT bytes FROM new_draft_image WHERE draft = ?1 ORDER BY pos";
            let mut rows = self.db.prepare(sql)?;
            let rows = rows.query_map([key as i64], |r| r.get::<_, Vec<u8>>(0))?;
            let all = rows.collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(Some(all.concat()))
        };
        read().map_err(|e: rusqlite::Error| format!("the store: {e}"))
    }

    /// Forgets an unfinished task: it was created.
    pub fn drop_draft(&mut self, key: u64) -> Result<(), String> {
        let mut write = || {
            let tx = self.db.transaction()?;
            let key = [key as i64];
            tx.execute("DELETE FROM new_draft WHERE key = ?1", key)?;
            tx.execute("DELETE FROM new_draft_image WHERE draft = ?1", key)?;
            tx.commit()
        };
        write().map_err(|e: rusqlite::Error| format!("the store: {e}"))
    }

    /// The stored layout as lines: the theme when one was chosen, the custom base layers by id, the views by name, then the cards by view and task.
    pub fn layout(&self) -> Result<String, String> {
        self.read_layout().map_err(|e| format!("the store: {e}"))
    }

    fn read_layout(&self) -> rusqlite::Result<String> {
        let mut text = String::new();
        let mut theme = self.db.prepare("SELECT name FROM theme")?;
        let mut rows = theme.query([])?;
        while let Some(r) = rows.next()? {
            text.push_str(&format!("theme {}\n", r.get::<_, String>(0)?));
        }
        let mut bases = self
            .db
            .prepare("SELECT id, opened, body FROM base_layer ORDER BY id")?;
        let mut rows = bases.query([])?;
        while let Some(r) = rows.next()? {
            let (id, opened): (i64, i64) = (r.get(0)?, r.get(1)?);
            let body: String = r.get(2)?;
            text.push_str(&format!("base {id} {opened} {body}\n"));
        }
        let mut views = self
            .db
            .prepare("SELECT name, zoom, pan_x, pan_y FROM view ORDER BY name")?;
        let mut rows = views.query([])?;
        while let Some(r) = rows.next()? {
            let (name, zoom): (String, f64) = (r.get(0)?, r.get(1)?);
            let (x, y): (f64, f64) = (r.get(2)?, r.get(3)?);
            text.push_str(&format!("view {name} {zoom} {x} {y}\n"));
        }
        let mut cards = self
            .db
            .prepare("SELECT view, task, x, y FROM card ORDER BY view, task")?;
        let mut rows = cards.query([])?;
        while let Some(r) = rows.next()? {
            let (view, task): (String, i64) = (r.get(0)?, r.get(1)?);
            let (x, y): (f64, f64) = (r.get(2)?, r.get(3)?);
            text.push_str(&format!("card {view} {task} {x} {y}\n"));
        }
        Ok(text)
    }

    /// Applies the lines of `text` to the stored layout, in order and in one transaction. A line
    /// that is not of the format is an error, and then nothing is applied.
    pub fn apply_layout(&mut self, text: &str) -> Result<(), String> {
        let lines = text.lines().filter(|l| !l.trim().is_empty());
        let changes = lines.map(change).collect::<Result<Vec<_>, _>>()?;
        self.write_layout(&changes)
            .map_err(|e| format!("the store: {e}"))
    }

    fn write_layout(&mut self, changes: &[Change]) -> rusqlite::Result<()> {
        let tx = self.db.transaction()?;
        for c in changes {
            match c {
                Change::View(view, [zoom, x, y]) => tx.execute(
                    "INSERT OR REPLACE INTO view (name, zoom, pan_x, pan_y) VALUES (?1, ?2, ?3, ?4)",
                    params![view, zoom, x, y],
                )?,
                Change::Card(view, task, [x, y]) => tx.execute(
                    "INSERT OR REPLACE INTO card (view, task, x, y) VALUES (?1, ?2, ?3, ?4)",
                    params![view, *task as i64, x, y],
                )?,
                Change::Theme(name) => tx.execute(
                    "INSERT OR REPLACE INTO theme (one, name) VALUES (1, ?1)",
                    params![name],
                )?,
                Change::Base(id, opened, body) => tx.execute(
                    "INSERT OR REPLACE INTO base_layer (id, opened, body) VALUES (?1, ?2, ?3)",
                    params![id, opened, body],
                )?,
                Change::NoBase(id) => {
                    tx.execute("DELETE FROM base_layer WHERE id = ?1", params![id])?
                }
                Change::Reset(view) => {
                    tx.execute("DELETE FROM card WHERE view = ?1", params![view])?;
                    tx.execute("DELETE FROM view WHERE name = ?1", params![view])?
                }
            };
        }
        tx.commit()
    }
}

/// A file of its own in the temp folder for a test, removed when the test ends.
#[cfg(test)]
pub struct TempDb(pub PathBuf);

#[cfg(test)]
impl TempDb {
    pub fn new(name: &str) -> TempDb {
        let name = format!("tf-store-{name}-{}.db", std::process::id());
        let path = std::env::temp_dir().join(name);
        let _ = std::fs::remove_file(&path);
        TempDb(path)
    }
}

#[cfg(test)]
impl Drop for TempDb {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn some() -> (Vec<Session>, Vec<Run>) {
        let sessions = vec![
            Session {
                id: 20,
                root: PathBuf::from("/h/dev/p"),
                tasks: vec![(20, Status::Done), (7, Status::Blocked)],
                at: 100,
                ended: Some(140),
                run: None,
                claude: None,
                saved: Some(Saved {
                    text: "# do\n\nit's".into(),
                    marks: vec![(7, "0a".into()), (20, "ff".into())],
                }),
                parts: vec![Part {
                    first: 0,
                    last: END,
                    ended: 5,
                    again: 6,
                    done: 1,
                    claude: "c".into(),
                }],
                title: "a title".into(),
                summary: "what it is".into(),
                service: vec![Spent {
                    model: "haiku-5-5".into(),
                    secs: 4,
                    fresh: 1_000,
                    cached: 2,
                    out: 30,
                    cost: 5_000,
                    unpriced: 1,
                }],
                hooks: vec![HookText {
                    name: "title".into(),
                    at: 130,
                    text: "it's".into(),
                    failed: "no answer".into(),
                }],
                ..Session::default()
            },
            Session {
                // the second session of its tasks
                id: (1 << 51) + 5,
                root: PathBuf::from("/h/dev/it's \"q\""),
                tasks: vec![(5, Status::Working), (6, Status::Pending)],
                at: 150,
                ended: None,
                run: Some(1798000000),
                claude: Some("d746a8bc-01a1-4548-94b5-e74de1e25e00".into()),
                finalizing: true,
                free: true,
                stays: vec![
                    Stay {
                        stage: Stage::Plan,
                        task: 0,
                        at: 7,
                        end: Some(9),
                        done: true,
                        secs: 3,
                    },
                    Stay {
                        stage: Stage::Implement,
                        task: 5,
                        at: 9,
                        end: None,
                        done: false,
                        secs: 0,
                    },
                ],
                steps: vec![
                    Step {
                        text: "it's first".into(),
                        tasks: vec![5, 6],
                        state: StepState::Now,
                    },
                    Step::default(),
                ],
                ..Session::default()
            },
        ];
        let runs = vec![Run {
            n: 1798000000,
            agent: "claude".into(),
            state: RunState::Ready,
            log: PathBuf::from("/h/.tf/.agents/1798000000.log"),
            note: "a note\nof two lines".into(),
            model: "claude-opus-5-6".into(),
        }];
        (sessions, runs)
    }

    #[test]
    fn the_sessions_and_the_runs_come_back_as_they_were_saved() {
        let file = TempDb::new("round");
        let (sessions, runs) = some();
        {
            let mut store = Store::open(&file.0).unwrap();
            assert_eq!(store.sessions().unwrap(), (vec![], vec![]));
            store.save_sessions(&sessions, &runs).unwrap();
        }
        // another process that opens the file finds them, in their order
        let mut store = Store::open(&file.0).unwrap();
        assert_eq!(store.sessions().unwrap(), (sessions.clone(), runs.clone()));
        // a save replaces what was there
        store.save_sessions(&sessions[1..], &[]).unwrap();
        assert_eq!(store.sessions().unwrap(), (sessions[1..].to_vec(), vec![]));
    }

    #[test]
    fn the_last_five_unfinished_tasks_are_a_stack_with_their_images() {
        let file = TempDb::new("drafts");
        let mut store = Store::open(&file.0).unwrap();
        let keys = |s: &Store| -> Vec<u64> { s.drafts().unwrap().iter().map(|d| d.0).collect() };
        store.keep_draft(9, "nine", &[b"ab", b"\0c"]).unwrap();
        for key in 1..=4 {
            store.keep_draft(key, "x", &[]).unwrap();
        }
        assert_eq!(keys(&store), [4, 3, 2, 1, 9]);
        assert_eq!(store.draft_images(9).unwrap().unwrap(), b"ab\0c");
        assert_eq!(store.draft_images(4).unwrap(), Some(vec![]));
        // the same one goes up and is not doubled; its images are the new ones
        store.keep_draft(9, "again", &[b"z"]).unwrap();
        drop(store);
        let mut store = Store::open(&file.0).unwrap();
        assert_eq!(keys(&store), [9, 4, 3, 2, 1]);
        assert_eq!(store.drafts().unwrap()[0].1, "again");
        assert_eq!(store.draft_images(9).unwrap().unwrap(), b"z");
        // a sixth pushes the oldest out, and with it its images
        for key in 5..=9 {
            store.keep_draft(key + 10, "y", &[]).unwrap();
        }
        assert_eq!(keys(&store), [19, 18, 17, 16, 15]);
        assert_eq!(store.draft_images(9).unwrap(), None);
        let left = "SELECT COUNT(*) FROM new_draft_image";
        let left: i64 = store.db.query_row(left, [], |r| r.get(0)).unwrap();
        assert_eq!(left, 0);
        store.drop_draft(17).unwrap();
        assert_eq!(keys(&store), [19, 18, 16, 15]);
    }

    #[test]
    fn the_layout_is_the_lines_applied_in_order() {
        let file = TempDb::new("layout");
        let mut store = Store::open(&file.0).unwrap();
        assert_eq!(store.layout().unwrap(), "");
        store
            .apply_layout("view tasks 0.5 10 -20.5\ncard tasks 7 100 200.5\ncard areas 7 -1 2\n\n")
            .unwrap();
        // a later line of the same card or view replaces the earlier one
        store
            .apply_layout(
                "card tasks 7 1 2\ncard tasks 3 0 0\nview tasks 2 0 0\nview areas 1 5 6\n",
            )
            .unwrap();
        let all = "view areas 1 5 6\nview tasks 2 0 0\ncard areas 7 -1 2\ncard tasks 3 0 0\ncard tasks 7 1 2\n";
        assert_eq!(store.layout().unwrap(), all);
        // a line that is no layout: an error that names it, and nothing of the text is applied
        for bad in [
            "card tasks 9 1 2\ncard tasks x 1 2\n",
            "view tasks 1 2\n",
            "card tasks 9 NaN 2\n",
            "card Tree 9 1 2\n",
            "reset\n",
            "theme pink\n",
            "drop everything\n",
        ] {
            let e = store.apply_layout(bad).unwrap_err();
            assert!(e.contains(bad.lines().last().unwrap()), "{e}");
            assert_eq!(store.layout().unwrap(), all, "{bad}");
        }
        // a reset forgets one view, and the lines after it are its new layout
        store
            .apply_layout("reset tasks\ncard tasks 8 4 4\n")
            .unwrap();
        assert_eq!(
            store.layout().unwrap(),
            "view areas 1 5 6\ncard areas 7 -1 2\ncard tasks 8 4 4\n"
        );
        // the theme is one, and a reset of a view does not touch it
        store.apply_layout("theme light\ntheme dark\n").unwrap();
        store.apply_layout("theme light\nreset areas\n").unwrap();
        let all = "theme light\ncard tasks 8 4 4\n";
        assert_eq!(store.layout().unwrap(), all);
        // another process that opens the file finds it
        drop(store);
        let store = Store::open(&file.0).unwrap();
        assert!(store.layout().unwrap().ends_with("card tasks 8 4 4\n"));
    }

    #[test]
    fn the_custom_base_layers_outlive_the_store_as_the_page_wrote_them() {
        let file = TempDb::new("bases");
        let mut store = Store::open(&file.0).unwrap();
        // the spaces of a name are its own
        let (one, two) = (r#"{"name":"the  bugs","steps":[]}"#, r#"{"steps":[ 1 ]}"#);
        let sent = format!("base 7 1 {one}\nbase 5 2 {two}\nbase 6 3 {{}}\nnobase 6\n");
        store.apply_layout(&sent).unwrap();
        store.apply_layout(&format!("base 7 4 {one}\n")).unwrap();
        for bad in ["base 8 1 {\n", "base 8 1\n", "base x 1 {}\n", "nobase\n"] {
            assert!(store.apply_layout(bad).is_err(), "{bad}");
        }
        drop(store);
        let store = Store::open(&file.0).unwrap();
        let all = format!("base 5 2 {two}\nbase 7 4 {one}\n");
        assert_eq!(store.layout().unwrap(), all);
    }

    #[test]
    fn a_file_that_is_no_store_is_an_error_that_names_it() {
        let file = TempDb::new("bad");
        std::fs::write(
            &file.0,
            "not a database, but long enough to be read as a header",
        )
        .unwrap();
        let e = Store::open(&file.0).err().unwrap();
        assert!(e.contains(&file.0.display().to_string()), "{e}");
    }

    #[test]
    fn the_questions_to_the_index_are_summed_by_command_and_go_with_the_log() {
        let mut db = Store::open(Path::new(":memory:")).unwrap();
        let of = |pos: u64, command: &str, size: u64| CodeUse {
            id: format!("u{pos}"),
            pos,
            command: command.into(),
            secs: 2,
            size,
        };
        let all = [
            of(1, "query", 5),
            of(2, "explore", 90),
            of(4, "query", 6),
            of(9, "node", 1),
        ];
        for _ in 0..2 {
            db.add_code("c", &all).unwrap();
        }
        let rows = |db: &Store| -> Vec<(String, u64, u64, u64)> {
            let spans = [0..3, 3..9];
            let all = by_command(spans.iter().flat_map(|s| db.code("c", s))).into_iter();
            all.map(|a| (a.command, a.uses, a.secs, a.size)).collect()
        };
        assert_eq!(
            rows(&db),
            [("explore".into(), 1, 2, 90), ("query".into(), 2, 4, 11)]
        );
        db.drop_log("c", &(0..3)).unwrap();
        assert_eq!(rows(&db), [("query".into(), 1, 2, 6)]);
    }

    #[test]
    fn the_skills_of_a_span_have_what_was_done_while_they_were_loaded() {
        let mut db = Store::open(Path::new(":memory:")).unwrap();
        let used = |pos: u64, skill: &str, cost: u64| Usage {
            id: pos.to_string(),
            pos,
            secs: 2,
            out: 3,
            model: "m".into(),
            cost: Some(cost),
            skill: skill.into(),
            ..Usage::default()
        };
        let all = [
            used(1, "", 90),
            used(2, "tf", 5),
            used(3, "tf", 5),
            used(4, "mr", 20),
            used(9, "tf", 1),
        ];
        db.add_usage("c", &all).unwrap();
        let of = |pos: u64, skill: &str| SkillUse {
            id: format!("u{pos}"),
            pos,
            skill: skill.into(),
        };
        // a second reading writes the same ones again
        for _ in 0..2 {
            db.add_skills("c", &[of(2, "tf"), of(4, "mr"), of(5, "read-only")])
                .unwrap();
        }
        let rows = |db: &Store, span: Range<u64>| -> Vec<(String, u64, u64, u64)> {
            let all = by_skill(db.skills("c", &span).into_iter()).into_iter();
            all.map(|s| (s.skill, s.uses, s.spent.secs, s.spent.cost))
                .collect()
        };
        let row = |name: &str, uses, secs, cost| (name.to_string(), uses, secs, cost);
        // the dearest first, no skill last
        assert_eq!(
            rows(&db, 0..9),
            [
                row("mr", 1, 2, 20),
                row("tf", 1, 4, 10),
                row("read-only", 1, 0, 0),
                row("", 0, 2, 90)
            ]
        );
        db.drop_log("c", &(0..5)).unwrap();
        assert_eq!(rows(&db, 0..9), [row("read-only", 1, 0, 0)]);
    }
}
