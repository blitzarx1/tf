//! `tf ui [--port <n>] [--no-open]`: the picture of the task graph, one for the whole machine. A single server, bound to `127.0.0.1` only, serves the embedded ui
//! (`ui_assets`), the graph of every registered `.tf` as JSON (`/graph`) and the changes of it as
//! server-sent events (`/events`), and it is where the agents meet the page: the sessions, the
//! picks and the plays. It keeps the layout the owner made on the page (`/layout`). It never
//! writes a `tf.md`.
//!
//! The server is the orchestrator of the plays, by rule and with no reasoning: for a play of the page
//! it always starts a new Claude Code in the background: its questions and its plan wait on the page
//! (`claude`). So any number of plans go on side by side. Implementations do so only when they
//! cannot meet (`held`).
//!
//! `tf ui` is a client: it asks the server recorded in `$HOME/.tf/.ui` (port and pid) and,
//! when none answers, starts one as a detached process (`tf ui --serve`, output in
//! `$HOME/.tf/.ui.log`) under a lock, so that two callers never start two. The server outlives
//! its caller; `tf stop` stops it and `tf ui restart` puts a new one in its place. The sessions outlive the server too: they are kept in the
//! store, `$HOME/.tf/.tf.db` (`store`), and the next server starts with them.
//!
//! The picture is the files on the disk (the index is read again on every poll, so a new `.tf`
//! shows up by itself), and an edit shows within a poll. Nothing is read from git.

use crate::account::{self, Account};
use crate::claude::{self, Work};
use crate::codegraph;
use crate::config;
use crate::groom::{self, Advice, For, Groom, Groomed, Guess};
use crate::hook::{self, Event, Reply};
use crate::images;
use crate::index;
use crate::models::{self, Model};
use crate::plan::{self, Plan};
use crate::progress::{self, Look, Stage, Stay, Step, StepState, ALL};
use crate::resume::{self, Handed};
use crate::seed;
use crate::service::{self, Said as HookSaid};
use crate::session_hook::{self, Hook, Input, Point};
use crate::skills;
use crate::store::{self, Indexed, Skilled, Spent, Store};
use crate::tags;
use crate::task::{bare_title, check_tag, is_flag, TITLE};
use crate::tfmd::graph::{Dir, Graph};
use crate::tfmd::parser::{is_session_id, Document, Kind, Pic, Priority, Task};
use crate::transcript::{self, Entry, Reading, Usage};
use crate::ui_assets;
use crate::ui_update::{self, Update};
use crate::version;
use crate::work;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

pub const USAGE: &str = "usage: tf ui [--quiet|--web|--no-open] [--port <n>]
       tf ui restart [--port <n>] [--no-open]
  One ui serves every registered .tf (`tf roots`) and every agent. `tf ui` asks the server
  recorded in ~/.tf/.ui; when none answers it starts one, detached (its output is in
  ~/.tf/.ui.log), prints the url and returns. Then it opens the native window, an app of
  macOS that tf makes in ~/.tf/tf.app, or brings the open one to the front. The window and the browser
  show the same page of the same server, also side by side; closing them does not stop it. The sessions, their history and the layout of the page are kept in
  ~/.tf/.tf.db: a server that starts finds them as the last one left them.
  The page shows the version of tf and updates it: the repository is asked for its version only on
  a click on `check for updates`.
  The server also places the plays of the page: to the agent that waits in the project of the
  task while no session runs there, else it starts Claude Code in the background, so plans go on
  side by side. An implementation starts from the page only when no other one runs in the same
  repository and none works or waits for a task it works or waits for.
  `tf stop` stops the server.
  restart   stop the server and start a new one, on the same port when --port gives no other; an
            open page finds it by itself, so the window is opened only when there is none
  --quiet   open the window only when neither a window nor a page is open, and leave an open one
            where it is: for an agent
  --web     open the browser, with the tab, the filters and the levels of the window when one is open
  --port    the port on 127.0.0.1 of a server that is started (default 7878, else a free one)
  --no-open open nothing: only make sure that the server runs";
const DEFAULT_PORT: u16 = 7878;
const POLL: Duration = Duration::from_secs(1);
const KEEP_ALIVE: Duration = Duration::from_secs(5);

#[derive(Debug, Default, PartialEq)]
struct Opts {
    port: Option<u16>,
    no_open: bool,
    /// Open the window only when nothing shows the page.
    quiet: bool,
    /// Open the browser.
    web: bool,
    restart: bool,
    /// Be the server, in the foreground: what `tf ui` starts detached.
    serve: bool,
}

fn parse_args(args: &[String]) -> Result<Opts, ()> {
    let mut o = Opts::default();
    o.restart = args.first().map(String::as_str) == Some("restart");
    let mut it = args.iter().skip(o.restart as usize);
    while let Some(a) = it.next() {
        if a == "--no-open" {
            o.no_open = true;
        } else if a == "--quiet" && !o.restart {
            o.quiet = true;
        } else if a == "--web" && !o.restart {
            o.web = true;
        } else if a == "--serve" && !o.restart {
            o.serve = true;
        } else if a == "--port" {
            o.port = Some(it.next().ok_or(())?.parse().map_err(|_| ())?);
        } else if let Some(p) = a.strip_prefix("--port=") {
            o.port = Some(p.parse().map_err(|_| ())?);
        } else {
            return Err(());
        }
    }
    if [o.no_open, o.quiet, o.web].iter().filter(|on| **on).count() > 1 {
        return Err(());
    }
    Ok(o)
}

fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

/// One registered `.tf` as a poll read it: its home folder, the document and the descriptions of the
/// tags on the disk.
#[derive(Clone)]
struct Source {
    root: PathBuf,
    doc: Document,
    /// What its tags mean (`tags.md`).
    tags: tags::Descriptions,
}

/// The projects of a task for the page: its project chips, each as a path relative to `home`
/// (the chip joined to the home folder of its `.tf`), or that home folder itself for a task with
/// no chip. So `/hmr` in `dev/exness/.tf` and a task of `dev/exness/hmr/.tf` are one project.
fn projects(t: &Task, root: &Path, home: Option<&Path>) -> Vec<String> {
    let mut out: Vec<String> = t
        .projects
        .iter()
        .map(|chip| match chip.trim_matches('/') {
            "" => index::label(root, home),
            rest => index::label(&root.join(rest), home),
        })
        .collect();
    if out.is_empty() {
        out.push(index::label(root, home));
    }
    out.dedup();
    out
}

/// The graph as the ui reads it (`ui/src/model.rs`): the tasks of every source in one picture.
/// Tasks without an id or a pic are left out, and so are links to ids that no file has; of the
/// tasks that share an id the one of the first source is drawn. A link may join tasks of two
/// files. The tasks come grouped by tree (a connected component of the links), the biggest tree
/// first, trees of the same size in the order of their first task (the order of the sources, then
/// of the file), and in that order inside a tree; the ui lays the trees out in that order. The
/// edges are sorted, each from the blocking task to the blocked one. Without `all` only the trees
/// that hold an open task ([todo] [draft] [backlog], no job) are given: the closed tasks nothing waits
/// on are history, not the picture of the work.
///
/// `tags` has what the tags mean, one entry for each `.tf` that describes the tag.
///
/// Each node has `root` (the home folder of its `.tf`, relative to `home`), `projects`
/// (`projects`), `blocked` (it has an open blocker),
/// `noplay` (why a play does not take it, empty when it does: `NoPlay`) and `locked` (an agent has
/// it: it is in a running session or in a play that waits).
/// A path for the owner's eye: `~/...` inside `home`, absolute elsewhere.
fn tilde(path: &Path, home: Option<&Path>) -> String {
    match home.and_then(|h| path.strip_prefix(h).ok()) {
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

/// Why the server does not do what a session asks.
#[derive(Debug, Clone, PartialEq, Eq)]
enum No {
    /// The request makes no sense.
    Bad(&'static str),
    /// A task is not of this session: the reason is for the agent, who tells the owner.
    Refused(String),
}

impl From<&'static str> for No {
    fn from(why: &'static str) -> No {
        No::Bad(why)
    }
}

/// The session that has the task `id`. One rule for all of the server: the running one with it; else, of the ones
/// that ended, the newest that changed the task or whose agent failed, for a session that only began to look at it
/// takes nothing from the one before; else the newest with it. None when the owner ended that one: an older one does not get
/// the task back.
///
/// A task goes through several sessions, one after another. What keeps them apart:
///
/// * a task is in one running session at most, and the next one starts when that is over (`State::may_take`);
/// * a running session whose agent is gone is ended by the one that takes its task (`State::take_from`);
/// * only the session that has the task offers the next step (`block_of`, `State::next_of`), and a saved plan
///   starts only while its tasks are unchanged and its own (`State::outdated`);
/// * an agent speaks for its own session only (`State::meant`).
///
/// Each is checked under the lock of the state, with the change that follows from it.
fn attached(id: u64, sessions: &[Session]) -> Option<&Session> {
    let with = || sessions.iter().filter(|s| s.has(id));
    if let Some(s) = with().find(|s| s.ended.is_none()) {
        return Some(s);
    }
    // one whose agent failed has its tasks, also when it came to none of them: it is what the owner continues
    let had = |s: &&Session| s.changed(id) || !s.left.is_empty();
    let last = with().filter(had).max_by_key(|s| s.ended);
    let last = last.or_else(|| with().max_by_key(|s| s.ended));
    last.filter(|s| !s.free)
}

/// Where a session that ended stands in the bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Block {
    /// It finalized, or its tasks went on in a later session, or are closed. It has no next step.
    History,
    /// The last stage it completed.
    Implemented,
    Planned,
    Groomed,
    /// It completed none, and has an open task.
    Stopped,
}

impl Block {
    fn name(self) -> &'static str {
        match self {
            Block::History => "history",
            Block::Implemented => "implemented",
            Block::Planned => "planned",
            Block::Groomed => "groomed",
            Block::Stopped => "stopped",
        }
    }
}

/// The block of the session `s`, which has ended. `task` finds an entry of the files.
fn block_of<'a>(
    s: &Session,
    sessions: &[Session],
    task: impl Fn(u64) -> Option<&'a Task>,
) -> Block {
    let done = |stage| progress::row(&s.stays, stage, ALL).is_some_and(|r| r.done);
    let open = |t: &Task| t.group() == 0 && t.kind != Kind::Job;
    // a task that came up in the talk after the end was in no stage yet
    let new = |id: u64| {
        s.stays.iter().all(|r| r.task != id)
            && task(id).is_some_and(open)
            && attached(id, sessions).is_some_and(|x| x.id == s.id)
    };
    let over = done(Stage::Finalize) && s.stage() == Some(Stage::Finalize);
    if s.free || over && !s.tasks.iter().any(|t| new(t.0)) {
        return Block::History;
    }
    // an answered question of its plan is no work that could go on
    let work = |t: &Task| t.kind != Kind::Question || open(t);
    let mine = |id: u64| attached(id, sessions).is_some_and(|x| x.id == s.id);
    let held = s.tasks.iter().filter_map(|t| Some((t.0, task(t.0)?)));
    let held: Vec<&Task> = held
        .filter(|(id, t)| work(t) && mine(*id))
        .map(|(_, t)| t)
        .collect();
    let left = held.iter().any(|t| open(t));
    match () {
        _ if left && s.saved.is_some() => Block::Planned,
        // an agent that failed after it closed the last task: how the session ends is left
        _ if !held.is_empty() && (done(Stage::Implement) || !left && !s.left.is_empty()) => {
            Block::Implemented
        }
        _ if !left => Block::History,
        _ if done(Stage::Plan) => Block::Planned,
        _ if done(Stage::Groom) => Block::Groomed,
        _ => Block::Stopped,
    }
}

/// Whether the agent of the session failed and the session still has a task: it can be continued or restarted.
fn failed(s: &Session, sessions: &[Session]) -> bool {
    let mine = |id: u64| attached(id, sessions).is_some_and(|x| x.id == s.id);
    s.ended.is_some() && !s.left.is_empty() && !s.free && s.tasks.iter().any(|t| mine(t.0))
}

/// What is in the folder `dir` of a repository after the work of an agent that failed: the branch, and how
/// many files are not committed. None when git knows no repository there.
fn left_in(dir: &Path) -> Option<String> {
    let (branch, files) = state_of(dir, &[])?;
    Some(format!("the branch {branch}, {}", uncommitted(files)))
}

fn uncommitted(files: usize) -> String {
    match files {
        0 => "nothing uncommitted".to_string(),
        1 => "1 file not committed".into(),
        n => format!("{n} files not committed"),
    }
}

/// Why the repository in `dir` is not ready for the next plan of the queue: another branch than the default one is
/// checked out, or files outside `.tf` are not committed. With `current` the sessions of the project commit on
/// whatever branch is checked out. None when it is ready, and when git knows no repository there.
fn unready(dir: &Path, current: bool) -> Option<String> {
    let (branch, files) = state_of(dir, &["--", ":/", ":(exclude).tf"])?;
    let head = work::git(
        dir,
        &["symbolic-ref", "--short", "refs/remotes/origin/HEAD"],
    );
    let head = head.and_then(|h| h.strip_prefix("origin/").map(String::from));
    let there = |b: &&str| {
        let name = format!("refs/heads/{b}");
        work::git(dir, &["rev-parse", "--verify", "--quiet", &name]).is_some()
    };
    let default = head.or_else(|| {
        ["main", "master"]
            .iter()
            .copied()
            .find(there)
            .map(String::from)
    });
    let default = default.filter(|b| !current && *b != branch);
    if default.is_none() && files == 0 {
        return None;
    }
    let default = default.map_or(String::new(), |b| format!(" instead of {b}"));
    Some(format!(
        "the branch {branch}{default}, {}",
        uncommitted(files)
    ))
}

/// The branch that is checked out in `dir`, and how many files are not committed, of the ones `only` names. None
/// when git knows no repository there.
fn state_of(dir: &Path, only: &[&str]) -> Option<(String, usize)> {
    let mut git = Command::new("git");
    git.args(["--no-optional-locks", "status", "--porcelain", "--branch"]);
    git.args(only);
    let said = git.current_dir(dir).stderr(Stdio::null()).output().ok()?;
    let said = said.status.success().then_some(said.stdout)?;
    let said = String::from_utf8_lossy(&said);
    let mut lines = said.lines();
    let head = lines.next()?.strip_prefix("## ")?;
    let head = head.split("...").next().unwrap_or(head);
    let branch = head.strip_prefix("No commits yet on ").unwrap_or(head);
    Some((branch.to_string(), lines.count()))
}

/// The text of an approved plan with the ids of the tasks it wrote, which it calls by their keys: who
/// implements it later has the text only.
fn with_keys(plan: &str, keys: &[(String, u64)]) -> String {
    let mut text = plan.trim_end().to_string();
    let named = keys
        .iter()
        .map(|(k, id)| format!("* `{k}` is the task {id}"));
    let keys: Vec<String> = named.collect();
    if !keys.is_empty() {
        let keys = keys.join("\n");
        text.push_str(&format!("\n\n## Tasks written from this plan\n\n{keys}\n"));
    }
    text
}

/// Why the queue of a project takes no more.
const FULL: &str = "the queue of the project has 10 plans: implement it now, or save it";

/// Why the plan with this text may not wait in a queue; None when it may.
fn unfit(plan: &str) -> Option<String> {
    let why = progress::queueable(plan).err()?;
    Some(format!("{}: {why}", plan::ONLY_MERGED))
}

/// Why a saved plan does not start: the tasks that are not as it knows them.
fn too_old(changed: &[u64]) -> String {
    let ids: Vec<String> = changed.iter().map(u64::to_string).collect();
    format!(
        "the plan is outdated: changed or worked by a later session since it was saved: {}",
        ids.join(" ")
    )
}

/// How far a task is in a stage, and the sessions that were in it: the id, when it began and when it ended.
type TaskLook = (Look, Vec<(u64, u64, u64)>);

/// Whether somebody works in the session `s`: it runs, and its agent is not one of the server whose process
/// is over and that nobody resumed.
fn works(s: &Session, runs: &[Run]) -> bool {
    let run = runs.iter().find(|r| Some(r.n) == s.run);
    let over = |r: &Run| {
        matches!(r.state, RunState::Done | RunState::Stopped)
            && r.note != IN_TERMINAL
            && r.note != UNSEEN
    };
    s.ended.is_none() && !run.is_some_and(over)
}

/// Why a play does not take a task. One rule for the page (the `noplay` of a node of the graph)
/// and for `POST /play`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NoPlay {
    /// It is not open: a play is worked as `tf -t`, which takes [todo] and [draft] only.
    Pic(Pic),
    /// It is a job: `tf -j` runs it.
    Job,
    /// It is a task of the running session of that id: an agent plans or works it.
    Session(u64),
    /// The session of that id grooms, and what it made of its tasks waits for the owner.
    Grooms(u64),
}

impl NoPlay {
    /// The reason of the task `id` of status `pic` and type `kind`, None when a play takes it. `sessions` and
    /// `runs` are the ones of the server.
    fn of(pic: Pic, kind: Kind, id: u64, sessions: &[Session], runs: &[Run]) -> Option<NoPlay> {
        if kind == Kind::Job {
            return Some(NoPlay::Job);
        }
        if pic.group() != 0 {
            return Some(NoPlay::Pic(pic));
        }
        let s = attached(id, sessions)?;
        match s {
            _ if !s.groomings.is_empty() => Some(NoPlay::Grooms(s.id)),
            _ if works(s, runs) => Some(NoPlay::Session(s.id)),
            _ => None,
        }
    }

    /// A task that an agent has: it is locked until the session ends.
    fn locked(self) -> bool {
        matches!(self, NoPlay::Session(_) | NoPlay::Grooms(_))
    }

    fn text(self) -> String {
        match self {
            NoPlay::Pic(p) => format!("{}: only an open task is played", p.name()),
            NoPlay::Job => "job: only an open task is played".into(),
            NoPlay::Session(session) => format!("locked: a task of the running session {session}"),
            NoPlay::Grooms(session) => {
                format!("locked: the session {session} grooms: accept or discard its results first")
            }
        }
    }
}

/// Whether the task `id` may be groomed: a draft, a task of the backlog or an open one, which is groomed again,
/// that nobody works. One rule for the page, for `POST /grooming` and, but for an open one, for
/// `POST /task/<id>/edit`.
fn groomable(pic: Pic, kind: Kind, id: u64, sessions: &[Session], runs: &[Run]) -> bool {
    // the rule of a play, for a task that is open to it whatever its state
    matches!(pic, Pic::Draft | Pic::Backlog | Pic::Todo)
        && NoPlay::of(Pic::Draft, kind, id, sessions, runs).is_none()
}

/// Whether the agent of the session `s` implements, as far as the server knows: its hooks say so, or
/// the server started it for that (also one it lost sight of), or it reported a task of its own.
fn implements(s: &Session, runs: &[Run], planners: &[Planner]) -> bool {
    if s.ended.is_some() || s.bare {
        return false;
    }
    if let Some(p) = planners
        .iter()
        .find(|p| Some(&p.claude) == s.claude.as_ref())
    {
        return p.mode == Mode::Implementing;
    }
    let run = runs.iter().find(|r| Some(r.n) == s.run);
    run.is_some_and(|r| r.state == RunState::Implementing || r.note == UNSEEN)
        || s.tasks
            .iter()
            .any(|(_, st)| matches!(st, Status::Working | Status::Blocked))
        || s.done() > s.parts.last().map_or(0, |p| p.done)
}

/// What an implementation touches: the repositories of its tasks, and its open tasks with the open
/// ones they are blocked by. A closed task holds no work.
struct Reach {
    places: BTreeSet<PathBuf>,
    work: BTreeSet<u64>,
}

impl Reach {
    fn of(tasks: &[(u64, Status)], sources: &[Source], g: &Graph) -> Reach {
        let mut places = BTreeSet::new();
        for (id, _) in tasks {
            let of = |s: &Source| {
                Some((
                    s.root.clone(),
                    s.doc.find(*id).map(|i| &s.doc.tasks[i])?.projects.clone(),
                ))
            };
            let Some((root, projects)) = sources.iter().find_map(of) else {
                continue;
            };
            // a project is the root of a repository; with none the task is about the home folder
            if projects.is_empty() {
                places.insert(root.clone());
            }
            places.extend(
                projects
                    .iter()
                    .map(|p| root.join(p.trim_start_matches('/'))),
            );
        }
        let open = tasks.iter().map(|t| t.0).filter(|id| g.is_open(*id));
        let work = open.flat_map(|id| g.cone(id, Dir::BlockedBy, |t| g.is_open(t)).0);
        Reach {
            places,
            work: work.collect(),
        }
    }

    /// Why the two must not go on side by side; None when they may. A task inside the cone of the
    /// other is in the work of both, so the one test covers the shared tasks and the shared cones.
    fn meets(&self, other: &Reach, home: Option<&Path>) -> Option<String> {
        if let Some(task) = self.work.intersection(&other.work).next() {
            return Some(format!("both need the task {task}"));
        }
        let place = self.places.intersection(&other.places).next()?;
        Some(format!("both work in {}", index::label(place, home)))
    }
}

/// The conversation an agent works a session in that had one before.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    /// It goes on in the conversation of the session, and has read all of it.
    On,
    /// A new conversation: the agent reads the plan or the tasks only.
    Fresh,
}

impl Way {
    /// What the body of a start says: the model, empty for none, and the way, when it says one.
    fn read(body: &str) -> (String, Option<Way>) {
        let way = |w: &str| match w {
            "on" => Some(Way::On),
            "fresh" => Some(Way::Fresh),
            _ => None,
        };
        let said = body.split_whitespace().find_map(way);
        let name = body.split_whitespace().filter(|w| way(w).is_none());
        (name.collect::<Vec<_>>().join(" "), said)
    }
}

/// The isolation of implementations: why the plan of the session `s` must not be implemented now,
/// beside the ones that run; None when it may.
fn held(
    s: &Session,
    sources: &[Source],
    g: &Graph,
    home: Option<&Path>,
    (sessions, runs, planners): (&[Session], &[Run], &[Planner]),
) -> Option<String> {
    let mine = Reach::of(&s.tasks, sources, g);
    if s.talk.answers() {
        return Some("waits until the agent of this session has answered you".into());
    }
    let others = sessions.iter().filter(|x| x.id != s.id);
    // an agent that answers may edit and commit, as in a terminal
    let mut running = others.filter(|x| x.talk.answers() || implements(x, runs, planners));
    running.find_map(|x| {
        let why = mine.meets(&Reach::of(&x.tasks, sources, g), home)?;
        if x.talk.answers() {
            return Some(format!(
                "waits for the session {}, whose agent answers you now: {why}",
                x.id
            ));
        }
        Some(format!(
            "waits for the session {}, which is implementing: {why} (`tf session end {}` when its agent is gone)",
            x.id, x.id
        ))
    })
}

/// The tasks of the saved plan of `s` that were changed since it was saved, or went on in a later session.
fn outdated<'a>(
    s: &Session,
    sessions: &[Session],
    task: impl Fn(u64) -> Option<&'a Task>,
) -> Vec<u64> {
    let Some(saved) = &s.saved else {
        return Vec::new();
    };
    let changed = saved.changed(|id| task(*id));
    let open = |id: u64| task(id).is_some_and(|t| t.group() == 0);
    let gone = |id: u64| open(id) && attached(id, sessions).is_some_and(|x| x.id != s.id);
    let ids = saved.marks.iter().map(|m| m.0);
    ids.filter(|id| changed.contains(id) || gone(*id)).collect()
}

/// What the server holds beside the files: the sessions, the agents it started and what it knows of them.
#[derive(Clone, Copy, Default)]
struct Desk<'a> {
    sessions: &'a [Session],
    runs: &'a [Run],
    /// The plans of the running sessions, by their ids: what the agents propose in plan mode.
    plans: &'a [(u64, Plan)],
    planners: &'a [Planner],
    /// How many entries the log of each session has.
    logs: Option<&'a HashMap<u64, usize>>,
    /// What each session used while it planned and while it implemented.
    stats: Option<&'a HashMap<u64, [Vec<Spent>; 2]>>,
    /// The skills each session used.
    skills: Option<&'a HashMap<u64, Vec<Skilled>>>,
    /// The questions of each session to the index of the code.
    code: Option<&'a HashMap<u64, Vec<Indexed>>>,
    /// Whether the owner may add tasks to the planning or the grooming of a session, by its id (`State::adds`).
    adds: Option<&'a HashMap<u64, Adds>>,
    /// Whether an agent may go on with each session, or why not, by its id.
    takes: Option<&'a HashMap<u64, Result<(), String>>>,
    /// Whether the owner may go on talking in each session that ended, or why not, by its id.
    talks: Option<&'a HashMap<u64, Result<(), String>>>,
    /// How long the conversation of each session is, in tokens.
    sizes: Option<&'a HashMap<u64, u64>>,
    /// How far the update of tf is; None is the same as nobody asked.
    update: Option<&'a Update>,
    /// The looks at tasks no session has yet, as JSON.
    grooms: Option<&'a serde_json::Value>,
    /// The sessions a model is looked for now, to implement their plan.
    looks: &'a [u64],
    /// The drafts that are groomed now, each after its session.
    drafts: &'a [(u64, u64)],
    /// The model of each running session that has no agent of the server, by its id.
    models: Option<&'a HashMap<u64, String>>,
    /// The next step of each session that waits for the owner (`State::next_of`), by its id.
    nexts: Option<&'a HashMap<u64, &'static str>>,
    /// How far each session is, by its id, and each task, as JSON (`State::progress_json`).
    ways: Option<&'a [HashMap<u64, serde_json::Value>; 2]>,
}

/// The sessions go out as they are, with their tasks that the files have: the running ones
/// in `sessions`, the ones whose plan the owner saved in `planned` (`saved` names the tasks that were
/// changed since), the other ended ones (`ended` is set) in `history`, the newest first; a session of an
/// agent the server started carries that agent (`agent`: its name, its state, the line that
/// resumes it, its log), and `ends` when the page may end it (`State::ends_from_the_page`). `held` says why the plan of a session must not be implemented now (`held`).
fn graph_json(sources: &[Source], home: Option<&Path>, desk: &Desk, all: bool) -> String {
    let Desk {
        sessions,
        runs,
        plans,
        planners,
        logs,
        stats,
        skills,
        code,
        adds,
        takes,
        sizes,
        update,
        grooms,
        looks,
        drafts,
        models: running_models,
        nexts,
        ways,
        talks,
    } = *desk;
    // (id, pic, task, source)
    let mut tasks: Vec<(u64, Pic, &Task, usize)> = Vec::new();
    let mut index: HashMap<u64, usize> = HashMap::new();
    for (s, src) in sources.iter().enumerate() {
        for t in &src.doc.tasks {
            let (Some(id), Some(pic)) = (t.id, t.pic) else {
                continue;
            };
            if let std::collections::hash_map::Entry::Vacant(e) = index.entry(id) {
                e.insert(tasks.len());
                tasks.push((id, pic, t, s));
            }
        }
    }
    let joined = Document {
        tasks: tasks.iter().map(|(_, _, t, _)| (*t).clone()).collect(),
        ..Document::default()
    };
    let g = Graph::new(&joined);
    let (mut edges, mut causes) = (BTreeSet::new(), BTreeSet::new());
    let mut root: Vec<usize> = (0..tasks.len()).collect();
    fn find(root: &mut [usize], mut i: usize) -> usize {
        while root[i] != i {
            root[i] = root[root[i]];
            i = root[i];
        }
        i
    }
    for (id, _, _, _) in &tasks {
        // a task is in the tree of the one it came from, as it is in the one of its blockers
        let blocks = g.next(*id, Dir::Blocking).iter().map(|n| (n, true));
        let caused = g.next(*id, Dir::Causes).iter().map(|n| (n, false));
        for (&n, blocks) in blocks.chain(caused) {
            if let (Some(&a), Some(&b)) = (index.get(id), index.get(&n)) {
                if blocks { &mut edges } else { &mut causes }.insert((*id, n));
                let (ra, rb) = (find(&mut root, a), find(&mut root, b));
                root[ra.max(rb)] = ra.min(rb); // the root is the first task of the tree
            }
        }
    }
    let mut trees: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for i in 0..tasks.len() {
        let r = find(&mut root, i);
        trees.entry(r).or_default().push(i);
    }
    let mut trees: Vec<Vec<usize>> = trees
        .into_values()
        .filter(|t| all || t.iter().any(|&i| tasks[i].2.is_open()))
        .collect();
    trees.sort_by_key(|t| (std::cmp::Reverse(t.len()), t[0]));
    let quoted = |v: &[String]| -> String {
        let v: Vec<String> = v.iter().map(|g| format!("\"{}\"", escape(g))).collect();
        v.join(",")
    };
    // left out when there is none, as every key that is mostly empty
    let commits_json = |v: &[String]| match v {
        [] => String::new(),
        v => format!(",\"commits\":[{}]", quoted(v)),
    };
    let mut nodes = Vec::new();
    let mut shown = HashSet::new();
    for tree in &trees {
        for &i in tree {
            let (id, pic, t, s) = &tasks[i];
            let home_of = &sources[*s].root;
            shown.insert(*id);
            let notes: Vec<String> = t
                .notes()
                .iter()
                .map(|(k, text)| format!("{{\"k\":\"{k}\",\"text\":\"{}\"}}", escape(text)))
                .collect();
            let blocked = g.next(*id, Dir::BlockedBy).iter().any(|b| g.is_open(*b));
            // an open task a running session holds is in progress, with that session; a done
            // task has the session its chip names. Only the page knows the state `in progress`
            let holder = sessions
                .iter()
                .find(|s| s.ended.is_none() && s.tasks.iter().any(|(t, _)| t == id))
                .filter(|_| t.group() == 0);
            let (state, session) = match (holder, &t.session) {
                (Some(s), _) => ("inprogress", s.claude.clone()),
                (None, Some(c)) => (pic.name(), Some(c.clone())),
                (None, None) => (pic.name(), None),
            };
            // an open task of a saved plan is planned: only the page knows that state too
            let last = attached(*id, sessions);
            let planned = last.is_some_and(Session::is_planned);
            let state = match holder.is_none() && t.group() == 0 && planned {
                true => "planned",
                false => state,
            };
            let session = session.map_or(String::new(), |c| {
                let resume = claude::resume_line(&c);
                format!(
                    ",\"session\":\"{}\",\"resume\":\"{}\"",
                    escape(&c),
                    escape(&resume)
                )
            });
            // the session it is attached to, or the last one that had it
            let owner = last.map_or(String::new(), |s| format!(",\"attached\":{}", s.id));
            let commits = commits_json(&t.commits);
            // the type, whatever the state; left out for a plain task
            let kind = match t.kind {
                Kind::Task => String::new(),
                k => format!(",\"type\":\"{}\"", k.name()),
            };
            // left out when none is set
            let priority = t
                .priority
                .map_or(String::new(), |p| format!(",\"priority\":\"{}\"", p.name()));
            let noplay = NoPlay::of(*pic, t.kind, *id, sessions, runs);
            let locked = noplay.is_some_and(NoPlay::locked);
            let noplay = noplay.map_or(String::new(), NoPlay::text);
            let may = groomable(*pic, t.kind, *id, sessions, runs);
            let groom = if may { ",\"groom\":true" } else { "" };
            // the state may hide the status: a session has it, or a saved plan
            let words = if may && *pic == Pic::Todo {
                ",\"regroom\":true"
            } else {
                ""
            };
            let way = ways.and_then(|w| w[1].get(id));
            let way = way.map_or(String::new(), |w| format!(",\"progress\":{w}"));
            nodes.push(format!(
                "{{\"id\":{id},\"title\":\"{}\",\"state\":\"{}\"{kind}{priority},\"tags\":[{}],\"root\":\"{}\",\"projects\":[{}],\"size\":{},\"body\":\"{}\",\"notes\":[{}],\"blocked\":{blocked}{owner}{words},\"noplay\":\"{}\",\"locked\":{locked}{groom}{commits}{session}{way}}}",
                // the state says that a task is cancelled, and the page strikes it by itself
                escape(bare_title(&t.title)),
                state,
                quoted(&t.tags),
                escape(&index::label(home_of, home)),
                quoted(&projects(t, home_of, home)),
                tree.len(),
                escape(&t.description()),
                notes.join(","),
                escape(&noplay)
            ));
        }
    }
    let pairs = |of: BTreeSet<(u64, u64)>| {
        let shown = of
            .iter()
            .filter(|(a, b)| shown.contains(a) && shown.contains(b));
        let pairs: Vec<String> = shown.map(|(a, b)| format!("[{a},{b}]")).collect();
        pairs.join(",")
    };
    let entry = |id: u64| index.get(&id).map(|i| &joined.tasks[*i]);
    let waits = |s: &Session| s.is_planned() && block_of(s, sessions, entry) == Block::Planned;
    let render = |s: &Session| {
        let tasks: Vec<String> = s
            .tasks
            .iter()
            .filter(|(t, _)| index.contains_key(t))
            .map(|(t, st)| format!("{{\"id\":{t},\"status\":\"{}\"}}", st.name()))
            .collect();
        let ended = s.ended.map_or(String::new(), |e| format!(",\"ended\":{e}"));
        // the commits of its tasks, each once, in the order of the plan
        let mut commits: Vec<String> = Vec::new();
        for c in s.tasks.iter().filter_map(|(t, _)| index.get(t)) {
            for c in &joined.tasks[*c].commits {
                if !commits.contains(c) {
                    commits.push(c.clone());
                }
            }
        }
        let commits = commits_json(&commits);
        let log = logs.and_then(|l| l.get(&s.id));
        let log = log.map_or(String::new(), |n| format!(",\"log\":{n}"));
        let stats = stats.and_then(|all| all.get(&s.id));
        // a row for each model; the cost in micro-dollars, exact enough and shorter
        let row = |u: &Spent| {
            let cost = u.cost / 1000;
            serde_json::json!([u.model, u.secs, u.fresh, u.cached, u.out, cost, u.unpriced])
        };
        let rows = |of: &[Spent]| serde_json::Value::from_iter(of.iter().map(row));
        let mut stats = stats.map_or(String::new(), |[plan, work]| {
            format!(",\"stats\":[{},{}]", rows(plan), rows(work))
        });
        // the same numbers, how often it was used, and whether it is a custom one of tf
        let skilled = |x: &Skilled| {
            let u = &x.spent;
            let cost = u.cost / 1000;
            serde_json::json!([
                x.skill, u.secs, u.fresh, u.cached, u.out, cost, u.unpriced, x.uses, x.custom
            ])
        };
        if let Some(all) = skills.and_then(|x| x.get(&s.id)) {
            let all = serde_json::Value::from_iter(all.iter().map(skilled));
            stats.push_str(&format!(",\"skills\":{all}"));
        }
        if let Some(all) = code.and_then(|x| x.get(&s.id)) {
            let row = |a: &Indexed| serde_json::json!([a.command, a.uses, a.secs, a.size]);
            let all = serde_json::Value::from_iter(all.iter().map(row));
            stats.push_str(&format!(",\"code\":{all}"));
        }
        if !s.service.is_empty() {
            stats.push_str(&format!(",\"service\":{}", rows(&s.service)));
        }
        let block = s.ended.map(|_| block_of(s, sessions, entry));
        let run = s.run.and_then(|n| runs.iter().find(|r| r.n == n));
        let next = nexts.and_then(|n| n.get(&s.id));
        // the page may end it: see `State::ends_from_the_page`
        let ends = match run {
            Some(r) if s.ended.is_none() && r.state.ends() => ",\"ends\":true",
            _ if s.bare => ",\"ends\":true",
            _ if block.is_some_and(|b| b != Block::History) && !waits(s) => ",\"ends\":true",
            _ => "",
        };
        let finalizing = match s.ended.is_none() && s.finalizing {
            true => ",\"finalizing\":true",
            false => "",
        };
        // what Claude Code said by itself: how far the plan is, and the plan that waits
        let planner = planners
            .iter()
            .find(|p| s.ended.is_none() && Some(&p.claude) == s.claude.as_ref());
        let mode = planner.map_or(String::new(), |p| {
            format!(
                ",\"mode\":\"{}\",\"approve\":{},\"plan\":\"{}\"",
                p.mode.name(),
                p.awaits_approval(),
                escape(&p.text)
            )
        });
        // a saved plan: its text, and the tasks that were changed since
        let mode = match s.saved.as_ref().filter(|_| waits(s)) {
            Some(saved) => {
                let changed = outdated(s, sessions, entry);
                let changed: Vec<String> = changed.iter().map(u64::to_string).collect();
                format!(
                    ",\"saved\":{{\"changed\":[{}]}},\"plan\":\"{}\"",
                    changed.join(","),
                    escape(&saved.text)
                )
            }
            // the one that implements it has the text too, unless it made a plan of its own
            None => match &s.saved {
                Some(saved) if mode.is_empty() => format!(",\"plan\":\"{}\"", escape(&saved.text)),
                _ => mode,
            },
        };
        let mode = match failed(s, sessions) {
            true => {
                let left = serde_json::Value::from_iter(s.left[1..].iter().cloned());
                format!("{mode},\"left\":{left}")
            }
            false => mode,
        };
        let mode = match s.refused.is_empty() {
            true => mode,
            false => format!("{mode},\"refused\":\"{}\"", escape(&s.refused)),
        };
        // its place in the queue of its project; or that it has none left there; or the place its plan would get
        let queues = s.saved.is_some() && waits(s) || planner.is_some_and(|p| p.awaits_approval());
        let text = match &s.saved {
            Some(saved) => Some(&saved.text),
            None => planner.map(|p| &p.text),
        };
        let unfit = text.filter(|_| queues).and_then(|t| unfit(t));
        let line = queue(&s.root, sessions);
        let mode = match (line.iter().position(|x| x.id == s.id), &s.queued) {
            (Some(at), Some(q)) => {
                let waits = match (at, pauses(&s.root, sessions)) {
                    (_, Some(x)) => format!("the queue waits for the failed session {}: continue it, restart it or end it", x.id),
                    (0, None) => q.waits.clone(),
                    _ => String::new(),
                };
                let line = serde_json::json!({
                    "at": at + 1,
                    "of": line.len(),
                    "waits": waits,
                    "on": q.on,
                    "model": models::find(&q.model).map_or("", |m| m.name),
                });
                format!("{mode},\"queued\":{line}")
            }
            _ if unfit.is_some() => {
                format!(
                    "{mode},\"unfit\":\"{}\"",
                    escape(&unfit.unwrap_or_default())
                )
            }
            _ if line.len() >= QUEUE => format!("{mode},\"full\":true"),
            _ if queues => format!("{mode},\"turn\":{}", line.len() + 1),
            _ => mode,
        };
        let works = running_models.and_then(|m| m.get(&s.id));
        let mode = match works.filter(|m| !m.is_empty()) {
            Some(m) => format!("{mode},\"model\":\"{}\"", escape(m)),
            None => mode,
        };
        // the model for the implementation, or that it is looked for
        let advice = s.hooks.iter().find(|h| h.name == groom::MODELS);
        let what = match !s.groomings.is_empty() || next == Some(&"plan") {
            true => For::Planning,
            false => For::Implementation,
        };
        let advice = advice.and_then(|h| Advice::of(&h.text, what));
        let mode = match (looks.contains(&s.id), advice) {
            (true, _) => format!("{mode},\"looks\":true"),
            (_, Some(a)) => format!("{mode},\"advice\":{}", a.json()),
            _ => mode,
        };
        let mode = match s.groomings.is_empty() {
            true => mode,
            false => {
                let all = serde_json::Value::from_iter(s.groomings.iter().map(Grooming::json));
                format!("{mode},\"groomings\":{all}")
            }
        };
        let mode = match next {
            Some(next) => format!("{mode},\"next\":\"{next}\""),
            None => mode,
        };
        let grooms = drafts.iter().filter(|d| d.0 == s.id);
        let grooms: Vec<String> = grooms.map(|d| d.1.to_string()).collect();
        let mode = match grooms.is_empty() {
            true => mode,
            false => format!("{mode},\"grooms\":[{}]", grooms.join(",")),
        };
        // a plan that could start now, and must not beside what runs
        let broke = failed(s, sessions) && s.stage().is_some_and(|x| x > Stage::Plan);
        let could = waits(s) || broke || planner.is_some_and(Planner::awaits_approval);
        let why = could.then(|| held(s, sources, &g, home, (sessions, runs, planners)));
        let why = why
            .flatten()
            .map_or(String::new(), |w| format!(",\"held\":\"{}\"", escape(&w)));
        let agent = run.map_or(String::new(), |r| {
            format!(
                ",\"agent\":{{\"name\":\"{}\",\"state\":\"{}\",\"model\":\"{}\",\"log\":\"{}\",\"note\":\"{}\"}}",
                escape(&r.agent),
                r.state.name(),
                escape(models::find(&r.model).map_or(&r.model, |m| m.name)),
                escape(&tilde(&r.log, home)),
                escape(&r.note)
            )
        });
        // the session of Claude Code and the line that resumes it, for a click on the page
        let claude = s.claude.as_ref().map_or(String::new(), |c| {
            let resume = claude::resume_line(c);
            format!(
                ",\"claude\":\"{}\",\"resume\":\"{}\"",
                escape(c),
                escape(&resume)
            )
        });
        let hook = |h: &HookText| serde_json::json!({"name": h.name, "at": h.at, "text": h.text, "failed": h.failed});
        let hooks = match s.hooks.is_empty() {
            true => String::new(),
            false => {
                let all = serde_json::Value::from_iter(s.hooks.iter().map(hook));
                format!(",\"hooks\":{all}")
            }
        };
        let takes = match takes.and_then(|t| t.get(&s.id)) {
            Some(Ok(())) => ",\"takes\":true".to_string(),
            Some(Err(why)) => format!(",\"busy\":\"{}\"", escape(why)),
            None => String::new(),
        };
        let talk = match (&s.talk, talks.and_then(|t| t.get(&s.id))) {
            (Talk::Answers, _) => ",\"answers\":true".to_string(),
            (_, None) => String::new(),
            (_, Some(Err(why))) => format!(",\"mute\":\"{}\"", escape(why)),
            (Talk::Failed(why), _) => {
                format!(",\"talks\":true,\"unanswered\":\"{}\"", escape(why))
            }
            _ => ",\"talks\":true".to_string(),
        };
        let adds = adds.and_then(|a| a.get(&s.id));
        let adds = adds.map_or(String::new(), |a| format!(",\"adds\":\"{}\"", a.name()));
        let takes = format!("{takes}{talk}{adds}");
        let way = ways.and_then(|w| w[0].get(&s.id));
        let way = way.map_or(String::new(), |w| format!(",\"progress\":{w}"));
        let size = sizes.and_then(|z| z.get(&s.id));
        let size = size.map_or(String::new(), |n| format!(",\"size\":{n}"));
        let block = block.map_or(String::new(), |b| format!(",\"block\":\"{}\"", b.name()));
        let title = match s.title.is_empty() {
            true => String::new(),
            false => format!(
                ",\"title\":\"{}\",\"summary\":\"{}\"",
                escape(&s.title),
                escape(&s.summary)
            ),
        };
        format!(
            "{{\"id\":{},\"root\":\"{}\",\"at\":{}{block}{title}{takes}{size}{hooks}{ended}{ends}{finalizing}{claude}{agent}{mode}{why}{commits}{log}{stats}{way},\"tasks\":[{}]}}",
            s.id,
            escape(&index::label(&s.root, home)),
            s.at,
            tasks.join(",")
        )
    };
    let running: Vec<String> = sessions
        .iter()
        .filter(|s| s.ended.is_none())
        .map(render)
        .collect();
    let mut ended: Vec<&Session> = sessions.iter().filter(|s| s.ended.is_some()).collect();
    ended.sort_by_key(|s| std::cmp::Reverse(s.ended));
    let (planned, ended): (Vec<_>, Vec<_>) = ended.into_iter().partition(|s| waits(s));
    let mut planned = planned;
    // the queues come first, in their order
    planned.sort_by_key(|s| s.queued.as_ref().map_or(u64::MAX, |q| q.place));
    let planned: Vec<String> = planned.into_iter().map(render).collect();
    let history: Vec<String> = ended.into_iter().map(render).collect();
    let labels = |roots: &[PathBuf]| {
        let set: BTreeSet<String> = roots.iter().map(|r| index::label(r, home)).collect();
        quoted(&set.into_iter().collect::<Vec<_>>())
    };
    let described = |s: &Source| {
        let root = escape(&index::label(&s.root, home));
        let one = |(tag, desc): (&String, &String)| {
            let (tag, desc) = (escape(tag), escape(desc));
            format!("{{\"name\":\"{tag}\",\"root\":\"{root}\",\"desc\":\"{desc}\"}}")
        };
        s.tags.iter().map(one).collect::<Vec<_>>()
    };
    let tags: Vec<String> = sources.iter().flat_map(described).collect();
    let roots: Vec<PathBuf> = sources.iter().map(|s| s.root.clone()).collect();
    let roots = labels(&roots);
    let plans: Vec<String> = plans
        .iter()
        .filter(|(g, p)| !p.is_empty() && sessions.iter().any(|s| s.id == *g && s.ended.is_none()))
        .map(|(g, p)| {
            let asked = planners.iter().flat_map(Planner::asked).collect::<Vec<_>>();
            let of = sessions.iter().find(|s| s.id == *g);
            let grooms = of.is_some_and(|s| !s.groomings.is_empty());
            let of = of.and_then(|s| s.claude.as_deref());
            let planner = planners.iter().find(|x| Some(x.claude.as_str()) == of);
            plan_json(*g, p, &asked, planner, grooms)
        })
        .collect();
    format!(
        "{{\"all\":{all},\"models\":{},\"grooms\":{},\"version\":{},\"roots\":[{}],\"plans\":[{}],\"tags\":[{}],\"nodes\":[{}],\"edges\":[{}],\"causes\":[{}],\"sessions\":[{}],\"history\":[{}],\"planned\":[{}]}}",
        models::json(),
        grooms.unwrap_or(&serde_json::json!([])),
        update.unwrap_or(&Update::Rest).json(),
        roots,
        plans.join(","),
        tags.join(","),
        nodes.join(","),
        pairs(edges),
        pairs(causes),
        running.join(","),
        history.join(","),
        planned.join(",")
    )
}

/// The plan of the session `g` as the page reads it: the reworked drafts, by the id of
/// their task, and the proposals and the questions, each with the id of its card. `awaits` says where an unanswered question is answered: on the
/// `page`, or in the `terminal` (a question of the model's own tool no hook waits for: its card is
/// not in `asked`). `change` says that its answer may be changed, `changed` that the model does not
/// have the new one yet. The questions of a session that `grooms` wait for the page, with no hook and no agent.
fn plan_json(g: u64, p: &Plan, asked: &[u64], planner: Option<&Planner>, grooms: bool) -> String {
    let list = |v: &[String]| {
        let v: Vec<String> = v.iter().map(|x| format!("\"{}\"", escape(x))).collect();
        format!("[{}]", v.join(","))
    };
    let proposals: Vec<String> = p
        .proposals
        .iter()
        .map(|x| {
            format!(
                "{{\"key\":\"{}\",\"title\":\"{}\",\"declined\":{},\"card\":{},\"tags\":{},\"after\":{},\"desc\":\"{}\"}}",
                x.key,
                escape(&x.title),
                x.declined,
                p.card(&x.key),
                list(&x.tags),
                list(&x.after),
                escape(&x.desc)
            )
        })
        .collect();
    let drafts: Vec<String> = p
        .drafts
        .iter()
        .map(|d| {
            // left out when the draft keeps the type it has
            let kind = match d.kind {
                Kind::Task => String::new(),
                k => format!(",\"type\":\"{}\"", k.name()),
            };
            format!(
                "{{\"id\":{},\"title\":\"{}\"{kind},\"tags\":{},\"after\":{},\"before\":{},\"cause\":{},\"desc\":\"{}\"}}",
                d.id,
                escape(&d.title),
                list(&d.tags),
                list(&d.after),
                list(&d.before),
                list(&d.cause),
                escape(&d.desc)
            )
        })
        .collect();
    let questions: Vec<String> = p
        .questions
        .iter()
        .map(|q| {
            let card = p.card(&q.key);
            let awaits = match q.answer {
                Some(_) => "",
                None if grooms || asked.contains(&card) => "page",
                None => "terminal",
            };
            let options: Vec<String> = q
                .options
                .iter()
                .map(|o| {
                    format!(
                        "{{\"label\":\"{}\",\"desc\":\"{}\"}}",
                        escape(&o.label),
                        escape(&o.desc)
                    )
                })
                .collect();
            let change = q.may_change() && (grooms || planner.is_some_and(Planner::takes_changes));
            let changed = planner.is_some_and(|p| p.changed.iter().any(|(k, _)| *k == q.key));
            format!(
                "{{\"key\":\"{}\",\"card\":{card},\"text\":\"{}\",\"answer\":\"{}\",\"change\":{change},\"changed\":{changed},\"awaits\":\"{awaits}\",\"header\":\"{}\",\"multi\":{},\"ends\":{},\"options\":[{}]}}",
                q.key,
                escape(&q.text),
                escape(q.answer.as_deref().unwrap_or("")),
                escape(&q.header),
                q.multi,
                q.ends(),
                options.join(",")
            )
        })
        .collect();
    format!(
        "{{\"session\":{g},\"proposals\":[{}],\"drafts\":[{}],\"questions\":[{}]}}",
        proposals.join(","),
        drafts.join(","),
        questions.join(",")
    )
}

/// The pairs of sources that share task ids, a line for each: of such tasks the page draws the one
/// of the earlier source only.
fn shared_ids(sources: &[Source]) -> Vec<String> {
    let mut first: HashMap<u64, usize> = HashMap::new();
    let mut pairs: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    for (i, s) in sources.iter().enumerate() {
        for id in s.doc.tasks.iter().filter_map(|t| t.id) {
            match first.get(&id) {
                Some(&a) if a != i => *pairs.entry((a, i)).or_default() += 1,
                Some(_) => {}
                None => {
                    first.insert(id, i);
                }
            }
        }
    }
    pairs
        .into_iter()
        .map(|((a, b), n)| {
            let (kept, dropped) = (index::tf_md(&sources[a].root), index::tf_md(&sources[b].root));
            format!(
                "tf ui: {} shares {n} task id(s) with {}: of those only the tasks of {} are drawn (see `tf sync`)",
                dropped.display(),
                kept.display(),
                kept.display()
            )
        })
        .collect()
}

/// The status of a task of a session, as the agent reports it: `pending` until it does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Status {
    Pending,
    Working,
    Blocked,
    Done,
}

impl Status {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Status::Pending => "pending",
            Status::Working => "working",
            Status::Blocked => "blocked",
            Status::Done => "done",
        }
    }

    /// The status an agent may report: every one but `pending`.
    fn parse(s: &str) -> Option<Status> {
        Status::named(s).filter(|st| *st != Status::Pending)
    }

    /// The status of the name `s`, as `name` gives it.
    pub(crate) fn named(s: &str) -> Option<Status> {
        [
            Status::Pending,
            Status::Working,
            Status::Blocked,
            Status::Done,
        ]
        .into_iter()
        .find(|st| st.name() == s)
    }
}

/// A session: the tasks an agent works, in the order of its plan, and the time of its last word.
/// `id` is a number of its own (`State::next_id`), given when the session is made: it never changes, and it is the id of
/// no task. `root` is the home folder of the `.tf` the agent works
/// in, which is where the plays of the page for that project go. Several sessions run side by
/// side. `ended` is the time it ended: it is then in the history, not running. `run` is the agent
/// the server started for it, when it did. The sessions are kept in the store (`store`), so they
/// outlive the server.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Session {
    pub(crate) id: u64,
    /// An agent plans in it and did not start it (`tf session start`): it is a plan in memory, and not stored.
    pub(crate) bare: bool,
    pub(crate) root: PathBuf,
    pub(crate) tasks: Vec<(u64, Status)>,
    pub(crate) at: u64,
    pub(crate) ended: Option<u64>,
    pub(crate) run: Option<u64>,
    /// The Claude Code session the agent works in (a UUID), when it said (`Tf-Claude`) or the
    /// server named it: `tf resume` opens it.
    pub(crate) claude: Option<String>,
    /// The approved plan. With `ended` set the owner saved it, or its agent failed, and it waits for its start;
    /// while a session that implements it runs, it is kept for the case that the agent fails.
    pub(crate) saved: Option<Saved>,
    /// The runs before this one, oldest first: it ended, and ran again with new tasks (`State::reopen`).
    pub(crate) parts: Vec<Part>,
    /// Its name and what it is about, as the session hook `title` said; empty before that.
    pub(crate) title: String,
    pub(crate) summary: String,
    /// What its session hooks said last, by name.
    pub(crate) hooks: Vec<HookText>,
    /// What the calls of the service model for it used (`service`), a sum for each model.
    pub(crate) service: Vec<Spent>,
    /// Why the implementation the owner asked for with another model did not start: its plan is saved.
    /// In memory only.
    pub(crate) refused: String,
    /// The owner chose an option of the question how it ends, and the agent does it now. New work
    /// takes it back (`State::plan_event`).
    pub(crate) finalizing: bool,
    /// The tasks it grooms, with no agent, until the owner accepted or discarded each. In memory only, as a
    /// plan is.
    pub(crate) groomings: Vec<Grooming>,
    /// The owner ended it: it is history, and nobody has its open tasks.
    pub(crate) free: bool,
    /// The stages it was in, by itself and with each of its tasks (`State::track`).
    pub(crate) stays: Vec<Stay>,
    /// The steps of its approved plan; none for a plan with no list of them.
    pub(crate) steps: Vec<Step>,
    /// Its agent failed: why, then a line for each repository with what is there of its work. The session that
    /// begins the work again has these lines too, for its agent. Empty for any other.
    pub(crate) left: Vec<String>,
    /// The owner went on talking in its conversation after its end: a moment before their last words there. What
    /// was said up to them is of this session, whatever begins with them.
    pub(crate) talked: Option<u64>,
    /// The answer to a message of the page; in memory only.
    pub(crate) talk: Talk,
    /// Its saved plan starts by itself, after the ones before it in its project.
    pub(crate) queued: Option<Queued>,
    /// The tasks the owner added while it is planned and its agent did not hear of; in memory only, as the plan is.
    pub(crate) added: Vec<u64>,
}

/// The place of a saved plan in the queue of its project, and how it is started.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Queued {
    /// The lowest one is first.
    pub(crate) place: u64,
    /// The id of the model.
    pub(crate) model: String,
    /// It goes on in the conversation that made the plan.
    pub(crate) on: bool,
    /// What the first one waits for; in memory only.
    pub(crate) waits: String,
}

/// Whether the owner may add tasks to what a session plans or grooms, and what that does. One rule for the button
/// of the page and for `POST /plan/<session>/include` (`State::adds`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Adds {
    /// Its agent plans, and has to think again: the page warns first.
    Warn,
    /// Its plan waits for the approval, or is saved: it is made again.
    Now,
    /// It grooms: each task has a call of its own.
    Groom,
}

impl Adds {
    fn name(self) -> &'static str {
        match self {
            Adds::Warn => "warn",
            Adds::Now => "now",
            Adds::Groom => "groom",
        }
    }
}

/// What becomes of a plan the owner approved, once it is saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Then {
    Start,
    Queue,
}

/// How many plans the queue of a project holds.
const QUEUE: usize = 10;

/// The queue of the project with the home folder `root`: the sessions whose saved plan starts by itself, the first
/// one first.
fn queue<'a>(root: &Path, sessions: &'a [Session]) -> Vec<&'a Session> {
    let place = |s: &Session| s.queued.as_ref().map(|q| q.place);
    let of = sessions.iter().filter(|s| s.root == root && s.is_planned());
    let mut all: Vec<&Session> = of.filter(|s| place(s).is_some()).collect();
    all.sort_by_key(|s| place(s));
    all
}

/// The session a queue waits for whatever else runs: the newest implementation of the project failed, and the
/// owner did not say yet what becomes of it. The next plan would build on work that is half done.
fn pauses<'a>(root: &Path, sessions: &'a [Session]) -> Option<&'a Session> {
    let began = |s: &Session| progress::row(&s.stays, Stage::Implement, ALL).map(|r| r.at);
    let of = sessions.iter().filter(|s| s.root == root);
    let last = of.filter_map(|s| Some((began(s)?, s)));
    let last = last.max_by_key(|(at, s)| (*at, s.ended.is_none()));
    last.map(|(_, s)| s).filter(|s| failed(s, sessions))
}

/// How far the answer to the message is that the owner sent from the page to an ended session.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) enum Talk {
    #[default]
    No,
    Answers,
    /// Why there is no answer.
    Failed(String),
}

impl Talk {
    fn answers(&self) -> bool {
        *self == Talk::Answers
    }
}

/// What stands before a question of the grooming of the task `id` in the plan of its session: by it the card of the
/// question hangs after the task, and the question goes when the result goes.
fn groom_asks(id: u64) -> String {
    format!("{id}: ")
}

/// How far a grooming is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GroomState {
    /// The hook is asked.
    Runs,
    /// The result waits for the owner.
    Ready,
    /// The owner accepted it, and `tf prepare` writes it.
    Writing,
    Failed,
}

/// The grooming of a task. What it makes of the task is a rework in the plan of its session
/// (`State::plans`), as the one of a draft an agent plans: the page draws both in one way, and no file has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Grooming {
    /// The task.
    id: u64,
    pub(crate) state: GroomState,
    /// The number of the result: the page forgets what was typed into an older one.
    n: u64,
    /// The task as it was when the hook was asked (`Task::mark`).
    mark: String,
    /// The status of the task: draft, backlog or todo.
    pic: Pic,
    /// The id of the model the owner picked; empty for the one of the hook.
    model: String,
    /// The last result and what the owner said to it.
    last: String,
    words: String,
    verdict: String,
    why: String,
    /// The type that is written: the one of the task until the owner picks another.
    kind: Kind,
    /// The type the model says fits it.
    fits: Option<Kind>,
    /// What went wrong: the call, or the writing of the result.
    failed: String,
}

impl Grooming {
    fn json(&self) -> serde_json::Value {
        let state = match self.state {
            GroomState::Runs => "runs",
            GroomState::Ready => "ready",
            GroomState::Writing => "writing",
            GroomState::Failed => "failed",
        };
        let fits = self.fits.filter(|k| *k != self.kind).map(Kind::name);
        serde_json::json!({"id": self.id, "state": state, "fits": fits, "n": self.n, "backlog": self.pic == Pic::Backlog, "todo": self.pic == Pic::Todo, "model": self.model, "verdict": self.verdict,
            "why": self.why, "failed": self.failed})
    }
}

/// A run of a session that is over: it ran again after it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Part {
    /// The conversation it was in: the next one may be in another.
    pub(crate) claude: String,
    /// The places of the run in the log of its conversation, the first and the one after its last;
    /// `store::END` when nothing had been said after it yet.
    pub(crate) first: u64,
    pub(crate) last: u64,
    /// The unix times it ended and the next one started: what is said after that is the next run.
    pub(crate) ended: u64,
    pub(crate) again: u64,
    /// How many tasks were done when the next one started: what is done after that is its work.
    pub(crate) done: usize,
}

/// The last word of a session hook about a session.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct HookText {
    pub(crate) name: String,
    /// The unix time of its last call.
    pub(crate) at: u64,
    /// Its last answer; a call that failed leaves it as it was.
    pub(crate) text: String,
    /// Why the last call gave no answer; empty when it did.
    pub(crate) failed: String,
}

/// What the commit of a plan wrote: the ids on the first line, then a line `<key> <id>` for each proposal.
fn written(body: &str) -> (Vec<u64>, Vec<(String, u64)>) {
    let (ids, keys) = body.split_once('\n').unwrap_or((body, ""));
    let ids = ids.split_whitespace().filter_map(|i| i.parse().ok());
    let keys = keys.lines().filter_map(|l| l.split_once(' '));
    let keys = keys.filter_map(|(k, id)| Some((k.to_string(), id.parse().ok()?)));
    (ids.collect(), keys.collect())
}

/// How far the work of a session is, as its session hooks need it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Phase {
    /// Nothing is planned yet, or the server does not know.
    #[default]
    Unknown,
    Grooming,
    /// The groomed task waits for the owner.
    Groomed,
    Planning,
    Planned,
    Implementing,
    /// The question how the session ends waits for the owner.
    Asking,
    Ended,
}

/// The phase a session was in at the last look, by which a change is a point of its hooks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Progress {
    phase: Phase,
    /// The end of this implementation was told already, with the question how the session ends.
    told: bool,
}

impl Progress {
    /// The session is in the phase `now`: the point it reached, if it is one.
    fn go(&mut self, now: Phase) -> Option<Point> {
        let was = std::mem::replace(&mut self.phase, now);
        if was == now {
            return None;
        }
        match now {
            Phase::Planning | Phase::Planned => self.told = false,
            Phase::Asking => self.told = true,
            _ => {}
        }
        match now {
            Phase::Grooming => Some(Point::Grooming),
            Phase::Groomed => Some(Point::Groomed),
            // a plan that goes back to the model is the same planning
            Phase::Planning => (was != Phase::Planned).then_some(Point::Planning),
            Phase::Planned => Some(Point::Planned),
            Phase::Asking => Some(Point::Implemented),
            Phase::Ended => {
                (was == Phase::Implementing && !self.told).then_some(Point::Implemented)
            }
            Phase::Unknown | Phase::Implementing => None,
        }
    }
}

/// A call of a session hook that waits or runs. A session has one of each hook at a time, and one of the hook
/// that grooms for each task.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Call {
    n: u64,
    session: u64,
    /// The task it grooms (`Session::groomings`); None for a call about the whole session.
    task: Option<u64>,
    hook: Hook,
    point: Point,
    runs: bool,
    /// The point that came while it ran: the newest one only.
    next: Option<(Hook, Point)>,
}

/// The grooming of a draft that an agent plans: the first step of its session, beside the start of the agent.
/// What it makes of the draft goes to the plan of the session as a rework, unless the agent was faster.
#[derive(Debug, Clone)]
struct DraftLook {
    n: u64,
    /// The id of its session.
    session: u64,
    id: u64,
    /// The draft as it was then (`Task::mark`).
    mark: String,
    kind: Kind,
    hook: Hook,
    begun: bool,
    /// What the plan shows of it: another rework there is a word of the agent, which stands.
    shown: Option<plan::Rework>,
    /// None while it waits or runs.
    said: Option<Result<Groomed, String>>,
}

impl Session {
    /// How many of its tasks were reported done.
    fn done(&self) -> usize {
        let done = |t: &&(u64, Status)| t.1 == Status::Done;
        self.tasks.iter().filter(done).count()
    }

    /// The hook `name` answered at `point`: its last words stay with the session, and what it used goes to
    /// the statistics.
    fn hears(&mut self, name: &str, point: Point, said: Result<HookSaid, String>) {
        if !self.hooks.iter().any(|h| h.name == name) {
            self.hooks.push(HookText {
                name: name.into(),
                ..HookText::default()
            });
        }
        let of = self.hooks.iter_mut().find(|h| h.name == name);
        let of = of.expect("it is there now");
        of.at = now();
        let said = match said {
            Ok(said) => said,
            Err(why) => {
                of.failed = why;
                return;
            }
        };
        let used = Spent {
            model: said.model,
            secs: said.secs,
            fresh: said.tokens[0],
            cached: said.tokens[1],
            out: said.tokens[2],
            cost: said.cost.unwrap_or(0),
            unpriced: said.cost.is_none() as u64,
        };
        // an answer that was used before is counted once
        if said.tokens != [0; 3] || said.cost != Some(0) {
            self.service = store::sum(self.service.iter().chain([&used]));
        }
        // two hooks have an answer of a fixed form, and one that has another form changes nothing; any other
        // hook is only shown
        let text = match name {
            session_hook::TITLE => match session_hook::titled(&said.text) {
                Some((title, summary)) => {
                    let text = format!("**{title}**\n\n{summary}");
                    (self.title, self.summary) = (title, summary);
                    Ok(text)
                }
                None => Err("its answer is not the JSON of a title and a summary"),
            },
            groom::MODELS => {
                let what = match point {
                    Point::Typing
                    | Point::Groom
                    | Point::Grooming
                    | Point::Groomed
                    | Point::Planning => For::Planning,
                    Point::Planned | Point::Implemented => For::Implementation,
                };
                let advice = Advice::read(&said.text);
                advice.map(|a| a.line(what)).ok_or(groom::NO_ADVICE)
            }
            // the result is on the card; the view of the session says why
            groom::GROOM if point == Point::Grooming => {
                let all = Groomed::unfinished(&said.text, 0, |_| false, |_| false);
                match all.title.is_empty() || all.desc.is_empty() {
                    true => Err(groom::NOT_GROOMED),
                    false => Ok(all.why),
                }
            }
            _ => Ok(said.text),
        };
        match text {
            // a look at the tasks that ends after the plan was ready comes too late
            Ok(_)
                if point == Point::Groom && Advice::of(&of.text, For::Implementation).is_some() => {
            }
            Ok(text) => (of.text, of.failed) = (text, String::new()),
            Err(why) => of.failed = why.into(),
        }
    }

    /// The session as the store keeps it. A grooming is in memory only: without it the session has ended, with the
    /// tasks that were accepted; None when there is none.
    fn kept(&self) -> Option<Session> {
        if self.groomings.is_empty() {
            return Some(self.clone());
        }
        let mut s = self.clone();
        let grooms = |id: u64| self.groomings.iter().any(|g| g.id == id);
        s.tasks.retain(|(t, _)| !grooms(*t));
        s.groomings.clear();
        s.ended = Some(s.at);
        s.tasks.first()?;
        Some(s)
    }

    fn has(&self, id: u64) -> bool {
        self.tasks.iter().any(|(t, _)| *t == id)
    }

    /// Whether it changed the task: it completed a stage with it, or began to implement it.
    fn changed(&self, id: u64) -> bool {
        let mut rows = self.stays.iter().filter(|r| r.task == id);
        rows.any(|r| r.done || r.stage == Stage::Implement)
    }

    /// The stage it was in last, by itself.
    fn stage(&self) -> Option<Stage> {
        let own = self.stays.iter().filter(|r| r.task == ALL);
        own.max_by_key(|r| (r.at, r.stage)).map(|r| r.stage)
    }

    /// It ended with a saved plan, which waits for its start as long as the session has its tasks.
    fn is_planned(&self) -> bool {
        self.ended.is_some() && self.saved.is_some()
    }
}

/// A plan the owner saved: its text, and the mark each of its tasks had then (`Task::mark`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Saved {
    pub(crate) text: String,
    pub(crate) marks: Vec<(u64, String)>,
}

impl Saved {
    /// The tasks that are not as they were when the plan was saved, or are gone; `now` finds a task.
    /// With one of them the plan is outdated: it was made for other tasks.
    fn changed<'a>(&self, now: impl Fn(&u64) -> Option<&'a Task>) -> Vec<u64> {
        let same = |id: &u64, mark: &String| now(id).is_some_and(|t| t.mark() == *mark);
        let changed = self.marks.iter().filter(|(id, mark)| !same(id, mark));
        changed.map(|(id, _)| *id).collect()
    }
}

/// How far the plan of a Claude Code session is, as its hooks say (`hook`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Planning,
    Ready,
    Implementing,
}

impl Mode {
    fn name(self) -> &'static str {
        match self {
            Mode::Planning => "planning",
            Mode::Ready => "plan ready",
            Mode::Implementing => "implementing",
        }
    }
}

/// What a hook of Claude Code waits for on the page.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Asked {
    /// The approval of the plan.
    Plan,
    /// The answers of these questions of the plan: their keys and the ids of their cards.
    Questions(Vec<(String, u64)>),
}

/// A Claude Code session that was in plan mode since its hooks speak, in memory only: how far its
/// plan is, the text of the plan once it is ready, and what its hooks wait for, by number.
#[derive(Debug, Clone, PartialEq)]
struct Planner {
    claude: String,
    mode: Mode,
    text: String,
    waits: Vec<(u64, Asked, Option<Reply>)>,
    /// The questions whose answer the owner changed since the model got it, by key, each with the
    /// answer the model has: its next question or plan goes back with the new ones.
    changed: Vec<(String, String)>,
}

impl Planner {
    fn awaits_approval(&self) -> bool {
        self.waits
            .iter()
            .any(|(_, asked, reply)| *asked == Asked::Plan && reply.is_none())
    }

    /// Whether an answer may still change: until the plan is approved, and not while the terminal asks
    /// for the approval, for the page cannot take the plan back from there.
    fn takes_changes(&self) -> bool {
        self.mode == Mode::Planning || self.awaits_approval()
    }

    /// The cards of the questions its hooks wait for.
    fn asked(&self) -> Vec<u64> {
        let open = self.waits.iter().filter(|(_, _, reply)| reply.is_none());
        open.flat_map(|(_, asked, _)| match asked {
            Asked::Plan => Vec::new(),
            Asked::Questions(q) => q.iter().map(|(_, card)| *card).collect(),
        })
        .collect()
    }
}

/// How far an agent the server started is. While its process runs: it plans, its plan waits for the
/// approval on the page, it implements. When the process ended well: it is done, or it stopped with
/// no approved plan; else it failed. It is resumed when its session speaks again after that, which
/// is the owner who opened it in a terminal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RunState {
    Planning,
    Ready,
    Implementing,
    Done,
    Stopped,
    Resumed,
    Failed,
}

impl RunState {
    pub(crate) fn name(self) -> &'static str {
        match self {
            RunState::Planning => "planning",
            RunState::Ready => "plan ready",
            RunState::Implementing => "implementing",
            RunState::Done => "done",
            RunState::Stopped => "stopped",
            RunState::Resumed => "resumed",
            RunState::Failed => "failed",
        }
    }

    /// The state of the name `s`, as `name` gives it.
    pub(crate) fn named(s: &str) -> Option<RunState> {
        [
            RunState::Planning,
            RunState::Ready,
            RunState::Implementing,
            RunState::Done,
            RunState::Stopped,
            RunState::Resumed,
            RunState::Failed,
        ]
        .into_iter()
        .find(|st| st.name() == s)
    }

    /// Whether the page may end the session of the agent: its plan waits, or its process ended and
    /// nobody resumed it.
    fn ends(self) -> bool {
        matches!(self, RunState::Ready | RunState::Done | RunState::Stopped)
    }

    /// Whether the process of the agent runs, as far as the server knows.
    fn runs(self) -> bool {
        matches!(
            self,
            RunState::Planning | RunState::Ready | RunState::Implementing
        )
    }
}

/// What a started agent says when the server stopped while it planned.
const LOST: &str = "the ui stopped while this agent planned, so the end of its plan was not seen: its output is in the log, and the line that resumes it works if it got that far";

/// What an agent that implemented when the server stopped says: its process may still work.
const UNSEEN: &str = "the ui stopped while this agent implemented: it may still be working, and its end is not seen here";

/// What an agent says that the owner ended to go on in a terminal.
const IN_TERMINAL: &str =
    "you go on with it in a terminal: the line that resumes it opens its session there";

/// What an agent says whose process ended before a plan was approved.
const NO_PLAN: &str =
    "it ended with no approved plan: the line that resumes it goes on from there in a terminal";

/// An agent the server started in the background for a play: which agent, how far it is, the
/// file its output goes to and, for a failed one, what went wrong. The line that resumes its
/// session in a terminal is made from the session of the Claude Code it runs (`Session::claude`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Run {
    pub(crate) n: u64,
    pub(crate) agent: String,
    pub(crate) state: RunState,
    pub(crate) log: PathBuf,
    pub(crate) note: String,
    /// The id of the model it was started with.
    pub(crate) model: String,
}

/// How the server starts Claude Code for a play: the folder of the logs of its runs
/// and the `PATH` it is started with (None: the one of the server), with the words that say whose
/// `PATH` that is.
#[derive(Debug, Clone)]
pub(crate) struct Start {
    logs: PathBuf,
    pub(crate) path: Option<String>,
    path_of: String,
    /// Whether it may ask Claude Code about the account of this machine and change it: the server of `tf ui` only,
    /// so that no test does.
    pub(crate) account: bool,
    /// Whether the session hooks run; only a test switches them off.
    hooks: bool,
    /// The `tf` that writes a groomed task: this program, but in a test.
    tf: PathBuf,
}

impl Start {
    /// The `PATH` of the server.
    fn inherit(logs: PathBuf) -> Start {
        Start {
            logs,
            path: None,
            path_of: "the process that started the ui".into(),
            hooks: true,
            account: false,
            tf: std::env::current_exe().unwrap_or_else(|_| "tf".into()),
        }
    }

    /// The `PATH` of the login shell `shell` of the owner (`$SHELL`), which is the one a terminal
    /// has, whoever started the server; the one of the server when the shell gives none. Says
    /// which.
    fn of_shell(logs: PathBuf, shell: Option<&Path>) -> Start {
        let Some(shell) = shell else {
            eprintln!("tf ui: $SHELL is not set: claude gets the PATH of this server");
            return Start::inherit(logs);
        };
        match claude::shell_path(shell, SHELL_WAIT) {
            Ok(path) => {
                let path_of = format!("`{} -l -i`", shell.display());
                eprintln!("tf ui: claude gets the PATH of {path_of}");
                Start {
                    path: Some(path),
                    path_of,
                    ..Start::inherit(logs)
                }
            }
            Err(e) => {
                eprintln!(
                    "tf ui: `{} -l -i` gave no PATH ({e}): claude gets the PATH of this server",
                    shell.display()
                );
                Start::inherit(logs)
            }
        }
    }
}

/// How long the server waits for the login shell to say its `PATH`, when it starts.
const SHELL_WAIT: Duration = Duration::from_secs(5);

/// What the server starts.
type Starter = Start;

/// The ended sessions the server keeps; the oldest go out first.
const HISTORY: usize = 150;

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// What the server holds: the last read of every source, the sessions, the graphs made of both
/// (the open trees, and all) and their version, which grows with every change.
pub(crate) struct State {
    version: u64,
    sources: Vec<Source>,
    /// `$HOME`: the names of the projects on the page are relative to it.
    pub(crate) home: Option<PathBuf>,
    sessions: Vec<Session>,
    /// The tasks the owner picked on the page (multiselect); an agent reads the ones of its
    /// project with `tf session picked`. Not part of the graph: a change of them is no `graph`
    /// event.
    picked: Vec<u64>,
    /// How the server starts Claude Code for a play.
    pub(crate) starter: Starter,
    /// The agents it started, oldest first.
    runs: Vec<Run>,
    /// The processes of the ones that run, by the number of the run: each leads a group of its own.
    procs: HashMap<u64, u32>,
    /// The agents the owner took over in a terminal, by run: the mode their work goes on in.
    handed: HashMap<u64, &'static str>,
    /// Where the sessions and the started agents are kept, so that they outlive the server; None:
    /// they live in memory only.
    store: Option<Store>,
    /// How many entries the log of each session has, as of the last change (`count_logs`).
    logs: HashMap<u64, usize>,
    /// What each session used, counted with them.
    stats: HashMap<u64, [Vec<Spent>; 2]>,
    skills: HashMap<u64, Vec<Skilled>>,
    code: HashMap<u64, Vec<Indexed>>,
    /// How long the conversation of each session is, in tokens, counted with them.
    sizes: HashMap<u64, u64>,
    /// The conversations that have a transcript on this machine (`follow_logs`).
    transcripts: BTreeSet<String>,
    /// The sessions and the started agents as the store has them.
    saved: (Vec<Session>, Vec<Run>),
    /// The plans of the running sessions, by session id, in memory only (`plan`).
    plans: Vec<(u64, Plan)>,
    /// What the hooks of Claude Code say of its sessions, in memory only.
    planners: Vec<Planner>,
    /// The last number given to a plan and to a wait of a hook.
    numbers: u64,
    /// The last id given to a session (`next_id`).
    last_id: u64,
    /// The commits of plans: the number, the home folder and the tasks they wrote, oldest first;
    /// an agent reads what others wrote (`tf plan changes`).
    changes: Vec<(u64, PathBuf, Vec<u64>)>,
    open: String,
    all: String,
    /// Who Claude Code works for (`account`). In memory only.
    pub(crate) account: Account,
    /// How far the update of tf from the page is (`ui_update`).
    pub(crate) update: Update,
    /// How far each session is, by its id: a change is a point of its hooks (`points`).
    progress: HashMap<u64, Progress>,
    /// The conversations whose plan the owner started with another model: it is saved first, and then
    /// implemented with this one, by an agent that goes on in the conversation when the flag says so: at once or in its turn.
    switch: HashMap<String, (&'static Model, bool, Then)>,
    /// The saved plans an agent implements in the conversation of the run, once the process of that is over.
    after: HashMap<u64, (u64, &'static Model)>,
    /// The looks at tasks before their planning, the oldest first (`groom`). In memory only.
    grooms: Vec<Groom>,
    /// The drafts that are groomed for the session that plans them, or were. In memory only.
    drafts: Vec<DraftLook>,
    /// The calls of session hooks that wait or run.
    calls: Vec<Call>,
    /// The hook files that are broken, each said once.
    broken: BTreeSet<String>,
    /// How often all transcripts were read (`follow_logs`).
    passes: u64,
    /// What a session whose agent failed had proposed in plan mode, by its id: it is there again when the agent
    /// goes on. In memory only, as every plan is.
    unfinished: HashMap<u64, Plan>,
}

impl State {
    fn new(sources: Vec<Source>, home: Option<PathBuf>, starter: Starter) -> State {
        let mut st = State {
            version: 1,
            sources,
            home,
            sessions: Vec::new(),
            picked: Vec::new(),
            starter,
            runs: Vec::new(),
            procs: HashMap::new(),
            handed: HashMap::new(),
            store: None,
            logs: HashMap::new(),
            stats: HashMap::new(),
            skills: HashMap::new(),
            code: HashMap::new(),
            switch: HashMap::new(),
            after: HashMap::new(),
            grooms: Vec::new(),
            drafts: Vec::new(),
            sizes: HashMap::new(),
            transcripts: BTreeSet::new(),
            saved: (Vec::new(), Vec::new()),
            plans: Vec::new(),
            planners: Vec::new(),
            numbers: 0,
            last_id: 0,
            changes: Vec::new(),
            open: String::new(),
            all: String::new(),
            update: Update::Rest,
            progress: HashMap::new(),
            calls: Vec::new(),
            broken: BTreeSet::new(),
            passes: 0,
            unfinished: HashMap::new(),
            account: Account::default(),
        };
        st.render();
        st
    }

    /// Takes the sessions and the started agents of `store`, as an earlier server left them, and
    /// keeps them there from now on. A session that ran is running again: its agent finds this
    /// server as it found the other. An agent that planned was followed by the server that
    /// started it, and nobody saw its end: it is failed, and its session ends into the history. One
    /// that implemented may still work: it is stopped for the server, and its session stays.
    fn keep_in(&mut self, store: Store) -> Result<(), String> {
        let (sessions, runs) = store.sessions()?;
        self.saved = (sessions.clone(), runs.clone());
        (self.sessions, self.runs) = (sessions, runs);
        self.store = Some(store);
        let known: Vec<String> = self.logged().into_iter().map(|(c, _)| c).collect();
        if let Some(store) = self.store.as_mut() {
            store.keep_logs(&known)?;
        }
        let mut lost = Vec::new();
        for r in self.runs.iter_mut().filter(|r| r.state.runs()) {
            if r.state == RunState::Implementing {
                (r.state, r.note) = (RunState::Stopped, UNSEEN.into());
                continue;
            }
            r.state = RunState::Failed;
            r.note = LOST.into();
            lost.push(r.n);
        }
        for n in lost {
            let of = |s: &&Session| s.run == Some(n) && s.ended.is_none();
            if let Some(session) = self.sessions.iter().find(of).map(|s| s.id) {
                self.fail(session, vec![LOST.into()]);
            }
        }
        self.count_logs();
        // what the sessions are now is no change
        for (id, phase) in self.phases() {
            self.progress.entry(id).or_default().go(phase);
        }
        self.render();
        self.persist();
        Ok(())
    }

    /// Writes the sessions and the started agents to the store when they differ from what it has.
    /// A write that fails is said once per change and tried again with the next one.
    /// A bare session is not stored: it holds no task, only a plan in memory.
    fn persist(&mut self) {
        let Some(store) = self.store.as_mut() else {
            return;
        };
        let real = self.sessions.iter().filter(|s| !s.bare);
        let real: Vec<Session> = real.filter_map(Session::kept).collect();
        if self.saved.0 == real && self.saved.1 == self.runs {
            return;
        }
        if let Err(e) = store.save_sessions(&real, &self.runs) {
            eprintln!("tf ui: the sessions are not saved: {e}");
        }
        self.saved = (real, self.runs.clone());
    }

    /// The Claude Code sessions whose log is kept: the ones of the sessions, each with the place of
    /// its last entry. None with no store.
    fn logged(&self) -> Vec<(String, Option<u64>)> {
        let Some(store) = &self.store else {
            return Vec::new();
        };
        let of = |s: &Session| {
            let parts = s.parts.iter().map(|p| p.claude.clone());
            parts.chain(s.claude.clone()).collect::<Vec<_>>()
        };
        let all: BTreeSet<String> = self.sessions.iter().flat_map(of).collect();
        let last = |c: String| {
            let last = store.last_log(&c);
            (c, last)
        };
        all.into_iter().map(last).collect()
    }

    /// Keeps what a transcript said and what its session used, unless the session went away
    /// meanwhile. What stands before the first entry that is kept was dropped: it stays so.
    fn keep_log(&mut self, claude: &str, (entries, used, skills, code): &Reading) {
        let known = |s: &Session| {
            s.claude.as_deref() == Some(claude) || s.parts.iter().any(|p| p.claude == claude)
        };
        if !self.sessions.iter().any(known) {
            return;
        }
        if let Some(store) = self.store.as_mut() {
            let first = store.first_log(claude).unwrap_or(0);
            let entries: Vec<Entry> = entries.iter().filter(|e| e.pos >= first).cloned().collect();
            let used: Vec<Usage> = used.iter().filter(|u| u.pos >= first).cloned().collect();
            let skills: Vec<_> = skills.iter().filter(|u| u.pos >= first).cloned().collect();
            let code: Vec<_> = code.iter().filter(|u| u.pos >= first).cloned().collect();
            let saved = store.add_log(claude, &entries);
            let saved = saved.and_then(|()| store.add_usage(claude, &used));
            let saved = saved.and_then(|()| store.add_skills(claude, &skills));
            if let Err(e) = saved.and_then(|()| store.add_code(claude, &code)) {
                eprintln!("tf ui: the log is not saved: {e}");
            }
        }
        self.count_logs();
    }

    /// The places of the logs that are the ones of the session `s`, each with its Claude Code session:
    /// each run it had, and the one it is in or ended with (`span`), the last one.
    fn spans(&self, s: &Session) -> Option<Vec<(String, std::ops::Range<u64>)>> {
        let store = self.store.as_ref()?;
        let place = |(i, p): (usize, &Part)| {
            // nothing had been said after it: it goes up to the first word of the next run in the same
            // conversation, or after its end
            let mut later = s.parts[i + 1..].iter().map(|x| Some(&x.claude));
            let same = later.any(|c| c == Some(&p.claude)) || s.claude.as_ref() == Some(&p.claude);
            let next = store.owner_after(&p.claude, if same { p.again } else { p.ended });
            let next = next.filter(|_| p.last == store::END);
            (p.claude.clone(), p.first..next.unwrap_or(p.last))
        };
        let mut all: Vec<_> = s.parts.iter().enumerate().map(place).collect();
        all.extend(self.span(s));
        (!all.is_empty()).then_some(all)
    }

    /// The places of the last run of the session `s`. One conversation may work several sessions, one
    /// after another, and one of them again: each run starts at the first message of the owner after
    /// the end of the one before it.
    fn span(&self, s: &Session) -> Option<(String, std::ops::Range<u64>)> {
        let (store, claude) = (self.store.as_ref()?, s.claude.clone()?);
        let same = self.sessions.iter().filter(|x| x.claude == s.claude);
        // when each run ended, and the moment up to which it was talked in after that
        let ends = same.filter_map(|x| Some((x.ended?, x.talked.or(x.ended)?)));
        let parts = self.sessions.iter().flat_map(|x| &x.parts);
        let parts = parts.filter(|p| p.claude == claude);
        let ends = ends.chain(parts.clone().map(|p| (p.ended, p.ended)));
        let before = |e: &(u64, u64)| s.ended.is_none_or(|mine| e.0 < mine);
        let mut again = s.parts.iter().rev();
        let again = again.find(|p| p.claude == claude).map(|p| p.again);
        let start = ends.filter(before).map(|e| e.1).chain(again).max();
        // a session that ended and has said nothing since has no next one
        let start = start.map_or(Some(0), |e| store.owner_after(&claude, e));
        let later = |e: Option<u64>| e.is_none_or(|e| s.ended.is_some_and(|mine| e > mine));
        let mut others = self.sessions.iter().filter(|x| x.id != s.id);
        let next = others.any(|x| x.claude == s.claude && later(x.ended))
            || parts.into_iter().any(|p| later(Some(p.ended)));
        let end = match s.talked {
            // the talk goes on until another session begins in this conversation
            Some(_) if !next => None,
            talked => talked
                .or(s.ended)
                .and_then(|e| store.owner_after(&claude, e)),
        };
        let end = end.unwrap_or(store::END);
        Some((claude, start.unwrap_or(end)..end))
    }

    /// Counts the entries of the log of each session (the page asks for a log when it grows), and what
    /// each used.
    fn count_logs(&mut self) {
        let count = |s: &Session| {
            let (spans, store) = (self.spans(s)?, self.store.as_ref()?);
            let n: usize = spans.iter().map(|(c, x)| store.count_log(c, x)).sum();
            (n > 0).then_some((s.id, n))
        };
        self.logs = self.sessions.iter().filter_map(count).collect();
        let used = |s: &Session| {
            let (spans, store) = (self.spans(s)?, self.store.as_ref()?);
            let runs: Vec<_> = spans.iter().map(|(c, x)| store.usage(c, x)).collect();
            let of = [0, 1].map(|i| store::sum(runs.iter().flat_map(|r| &r[i])));
            let mut all = of.iter().flatten();
            let some = all.any(|u| u.secs + u.fresh + u.cached + u.out > 0);
            some.then_some((s.id, of))
        };
        self.stats = self.sessions.iter().filter_map(used).collect();
        let custom = self.sources.iter().flat_map(|s| skills::names(&s.root));
        let custom: HashSet<String> = custom.collect();
        let skilled = |s: &Session| {
            let (spans, store) = (self.spans(s)?, self.store.as_ref()?);
            let mut all = store::by_skill(spans.iter().flat_map(|(c, x)| store.skills(c, x)));
            for x in &mut all {
                x.custom = custom.contains(&x.skill);
            }
            let some = all.iter().any(|x| !x.skill.is_empty());
            some.then_some((s.id, all))
        };
        self.skills = self.sessions.iter().filter_map(skilled).collect();
        let asked = |s: &Session| {
            let (spans, store) = (self.spans(s)?, self.store.as_ref()?);
            let all = store::by_command(spans.iter().flat_map(|(c, x)| store.code(c, x)));
            (!all.is_empty()).then_some((s.id, all))
        };
        self.code = self.sessions.iter().filter_map(asked).collect();
        let size = |s: &Session| Some((s.id, self.store.as_ref()?.size(s.claude.as_deref()?)?));
        self.sizes = self.sessions.iter().filter_map(size).collect();
    }

    /// The log of the session `s`, the runs of it one after another.
    fn said(&self, s: &Session) -> Result<Vec<Entry>, String> {
        let Some((spans, store)) = self.spans(s).zip(self.store.as_ref()) else {
            return Ok(Vec::new());
        };
        let runs = spans.iter().map(|(c, x)| store.log(c, x));
        Ok(runs.collect::<Result<Vec<_>, _>>()?.concat())
    }

    /// The log of the session `session` as the page reads it.
    fn log_json(&self, session: u64) -> Result<String, &'static str> {
        let s = self.sessions.iter().find(|s| s.id == session);
        let s = s.ok_or("no such session")?;
        let entries = self.said(s).map_err(|_| "the log cannot be read")?;
        let entries: Vec<serde_json::Value> = entries.iter().map(Entry::json).collect();
        Ok(serde_json::Value::from(entries).to_string())
    }

    /// Forgets the log of the session `s`, which goes: each run of it with what stands before it and is
    /// of no other session of its conversation, or all of it when there is none.
    fn drop_log(&mut self, s: &Session) {
        let mine = self.spans(s).unwrap_or_default();
        let others = self.sessions.iter().filter(|x| x.id != s.id);
        let others = others.filter_map(|x| self.spans(x)).flatten();
        let others: Vec<(String, std::ops::Range<u64>)> = others.collect();
        let mut gone = Vec::new();
        for (claude, x) in mine {
            let mut theirs = others.iter().filter(|o| o.0 == claude).peekable();
            if theirs.peek().is_none() {
                gone.push((claude, 0..store::END));
                continue;
            }
            // a run with no end is the last one: what was said after it is of the ones that stay
            if x.end != store::END {
                let ends = theirs.map(|o| o.1.end).filter(|e| *e <= x.start);
                let from = ends.max().unwrap_or(0);
                gone.push((claude, from..x.end));
            }
        }
        for (claude, span) in gone {
            if let Some(Err(e)) = self.store.as_mut().map(|s| s.drop_log(&claude, &span)) {
                eprintln!("tf ui: a log is not dropped: {e}");
            }
        }
    }

    /// The name of the model the Claude Code session `claude` runs, as its last answer says; empty when it
    /// is not known.
    fn model_of(&self, claude: &str) -> String {
        let home = self.home.as_deref();
        let name = home.and_then(|h| transcript::model(h, claude));
        name.map_or(String::new(), |n| models::called(&n))
    }

    /// Why a play does not take the task `id`; None when it does, and for an id no file has.
    fn noplay(&self, id: u64) -> Option<NoPlay> {
        let tasks = self.sources.iter().flat_map(|s| &s.doc.tasks);
        let of = |t: &Task| t.pic.map(|p| (p, t.kind));
        let (pic, kind) = tasks.filter(|t| t.id == Some(id)).find_map(of)?;
        NoPlay::of(pic, kind, id, &self.sessions, &self.runs)
    }

    /// Whether the page may end the session, which frees its open tasks: one that rests, or one of
    /// an agent the server started whose plan waits, or whose process ended and that nobody resumed. So the page
    /// touches no agent that works. A session with no task
    /// yet may go too: it comes back with the next word of its Claude Code.
    fn ends_from_the_page(&self, session: u64) -> bool {
        let Some(s) = self.sessions.iter().find(|s| s.id == session) else {
            return false;
        };
        if s.bare {
            return true;
        }
        if s.ended.is_some() {
            return self.rests(s);
        }
        let run = self.runs.iter().find(|r| Some(r.n) == s.run);
        run.is_some_and(|r| r.state.ends())
    }

    /// The block of the session, which has ended.
    fn block(&self, s: &Session) -> Block {
        block_of(s, &self.sessions, |id| self.task(id))
    }

    /// Whether the session has ended, and waits for the owner with no saved plan.
    fn rests(&self, s: &Session) -> bool {
        let block = || self.block(s);
        s.ended.is_some() && ![Block::History, self.saved_block(s)].contains(&block())
    }

    /// The block in which the saved plan of the session waits for its start; one it is never in without a plan.
    fn saved_block(&self, s: &Session) -> Block {
        match s.is_planned() {
            true => Block::Planned,
            false => Block::History,
        }
    }

    /// The open tasks that are attached to the session, in its order.
    fn open_of(&self, s: &Session) -> Vec<u64> {
        let open = |id: &u64| {
            let task = self.task(*id);
            task.is_some_and(|t| t.group() == 0 && t.kind != Kind::Job)
                && attached(*id, &self.sessions).is_some_and(|x| std::ptr::eq(x, s))
        };
        s.tasks.iter().map(|t| t.0).filter(open).collect()
    }

    /// What the owner does next with the session: `groom` its results, `plan` its open tasks, `approve` its
    /// plan, `start` the saved one, or say how it ends (`finalize`). None while it waits for nothing, and for one
    /// of the history.
    fn next_of(&self, s: &Session) -> Option<&'static str> {
        if s.ended.is_some() {
            return match self.block(s) {
                Block::History => None,
                Block::Planned if s.is_planned() => Some("start"),
                _ => (!self.open_of(s).is_empty()).then_some("plan"),
            };
        }
        if !s.groomings.is_empty() {
            let waits = |g: &Grooming| matches!(g.state, GroomState::Ready | GroomState::Failed);
            return s.groomings.iter().any(waits).then_some("groom");
        }
        let mut planners = self.planners.iter();
        let planner = planners.find(|p| s.claude.as_ref() == Some(&p.claude));
        if planner.is_some_and(Planner::awaits_approval) {
            return Some("approve");
        }
        if self.asks_the_end(s) {
            return Some("finalize");
        }
        (!works(s, &self.runs) && !self.open_of(s).is_empty()).then_some("plan")
    }

    /// Whether the question how the session ends waits for the owner.
    fn asks_the_end(&self, s: &Session) -> bool {
        let plan = self.plans.iter().find(|(g, _)| *g == s.id).map(|p| &p.1);
        let ends = |key: &String| {
            let mut all = plan.iter().flat_map(|p| &p.questions);
            all.any(|q| q.key == *key && q.ends() && q.answer.is_none())
        };
        let mut planners = self.planners.iter();
        let planner = planners.find(|p| s.claude.as_ref() == Some(&p.claude));
        planner.is_some_and(|p| {
            let mut open = p.waits.iter().filter(|w| w.2.is_none());
            open.any(|w| matches!(&w.1, Asked::Questions(q) if q.iter().any(|(k, _)| ends(k))))
        })
    }

    /// Makes the graphs again; true when the picture changed.
    fn render(&mut self) -> bool {
        let home = self.home.as_deref();
        let real = self.sessions.iter();
        let real = real.filter(|s| !s.bare && s.groomings.is_empty());
        let takes = real.clone().map(|s| (s.id, self.takes(s))).collect();
        let adds = self.sessions.iter();
        let adds = adds.filter_map(|s| Some((s.id, self.adds(s)?))).collect();
        let talks = real.filter(|s| s.ended.is_some() && s.claude.is_some());
        let talks = talks.map(|s| (s.id, self.talks(s))).collect();
        let grooms = self.grooms_json();
        let next = |s: &Session| Some((s.id, self.next_of(s)?));
        let nexts: HashMap<u64, &'static str> = self.sessions.iter().filter_map(next).collect();
        let ways = self.progress_json(&nexts);
        // an agent of the server has the model it was started with
        let own = self.sessions.iter().filter(|s| s.ended.is_none());
        let own = own.filter(|s| {
            let mut runs = self.runs.iter();
            !runs.any(|r| Some(r.n) == s.run && r.state.runs())
        });
        let model = |s: &Session| Some((s.id, self.model_of(s.claude.as_deref()?)));
        let models: HashMap<u64, String> = own.filter_map(model).collect();
        let looks = self.calls.iter();
        let looks = looks.filter(|c| {
            let ready = [Point::Planned, Point::Groomed].contains(&c.point);
            c.hook.name == groom::MODELS && ready
        });
        let looks: Vec<u64> = looks.map(|c| c.session).collect();
        let drafts = self.drafts.iter().filter(|d| d.said.is_none());
        let drafts: Vec<(u64, u64)> = drafts.map(|d| (d.session, d.id)).collect();
        let desk = Desk {
            sessions: &self.sessions,
            runs: &self.runs,
            plans: &self.plans,
            planners: &self.planners,
            logs: Some(&self.logs),
            stats: Some(&self.stats),
            skills: Some(&self.skills),
            code: Some(&self.code),
            adds: Some(&adds),
            takes: Some(&takes),
            talks: Some(&talks),
            sizes: Some(&self.sizes),
            update: Some(&self.update),
            grooms: Some(&grooms),
            looks: &looks,
            drafts: &drafts,
            models: Some(&models),
            nexts: Some(&nexts),
            ways: Some(&ways),
        };
        let mut all = graph_json(&self.sources, home, &desk, true);
        let account = self.account.json();
        if !account.is_null() {
            all.insert_str(1, &format!("\"account\":{account},"));
        }
        let changed = all != self.all;
        if changed {
            self.open = graph_json(&self.sources, home, &desk, false);
            self.all = all;
        }
        changed
    }

    /// Renders again and, when the picture changed, tells the pages. Every change of the sessions
    /// comes through here, so this is where they are saved.
    /// The session hooks see every change here too (`points`).
    pub(crate) fn render_and_tell(&mut self, shared: &Shared) {
        self.points();
        self.track(now());
        if self.hooks_wait() {
            shared.changed.notify_all();
        }
        self.persist();
        if self.render() {
            self.version += 1;
            shared.changed.notify_all();
        }
    }

    /// Whether a call of a session hook, or the grooming of a draft, waits for its start (`run_hooks`).
    fn hooks_wait(&self) -> bool {
        self.calls.iter().any(|c| !c.runs) || self.drafts.iter().any(|d| !d.begun)
    }

    /// How far each session is, from what the server knows: the hooks of Claude Code, the agents it
    /// started and the tasks that were reported.
    fn phases(&self) -> Vec<(u64, Phase)> {
        let of = |s: &Session| {
            if s.ended.is_some() {
                // a saved plan is no work that ended
                return match s.saved {
                    Some(_) => Phase::Unknown,
                    None => Phase::Ended,
                };
            }
            if !s.groomings.is_empty() {
                let any = |of: &[GroomState]| s.groomings.iter().any(|g| of.contains(&g.state));
                return match () {
                    _ if any(&[GroomState::Runs]) => Phase::Grooming,
                    _ if any(&[GroomState::Ready, GroomState::Writing]) => Phase::Groomed,
                    _ => Phase::Unknown,
                };
            }
            let plan = self.plans.iter().find(|(g, _)| *g == s.id).map(|p| &p.1);
            let planner = self
                .planners
                .iter()
                .find(|p| s.claude.as_ref() == Some(&p.claude));
            match planner.map(|p| p.mode) {
                Some(Mode::Ready) => Phase::Planned,
                Some(Mode::Planning) => {
                    let has = plan.is_some_and(|p| !p.standing().is_empty());
                    match has || !s.tasks.is_empty() {
                        true => Phase::Planning,
                        false => Phase::Unknown,
                    }
                }
                _ if self.asks_the_end(s) => Phase::Asking,
                _ if implements(s, &self.runs, &self.planners) => Phase::Implementing,
                _ => Phase::Unknown,
            }
        };
        self.sessions.iter().map(|s| (s.id, of(s))).collect()
    }

    /// The stage each running session is in, by its id; None when the server does not know.
    fn stages(&self) -> HashMap<u64, Stage> {
        let phases: HashMap<u64, Phase> = self.phases().into_iter().collect();
        let of = |s: &Session| {
            let phase = phases.get(&s.id).copied().unwrap_or_default();
            let run = self.runs.iter().find(|r| Some(r.n) == s.run);
            let plans = run.is_some_and(|r| r.state == RunState::Planning);
            let mut planners = self.planners.iter();
            let planner = planners.find(|p| s.claude.as_ref() == Some(&p.claude));
            let plans = planner.map_or(plans, |p| p.mode != Mode::Implementing);
            let known = || s.stays.iter().rfind(|r| r.task == ALL && r.end.is_none());
            match phase {
                _ if s.ended.is_some() || phase == Phase::Asking => None,
                _ if !s.groomings.is_empty() => Some(Stage::Groom),
                _ if plans => Some(Stage::Plan),
                Phase::Implementing if s.finalizing => Some(Stage::Finalize),
                Phase::Implementing => Some(Stage::Implement),
                // the server was restarted: its agent goes on where it was
                _ => known().map(|r| r.stage),
            }
        };
        let all = self.sessions.iter();
        all.filter_map(|s| Some((s.id, of(s)?))).collect()
    }

    /// Whether the task is worked no more: it was reported done, or its entry is closed.
    fn is_closed(&self, s: &Session, id: u64) -> bool {
        let done = s.tasks.contains(&(id, Status::Done));
        done || self.task(id).is_none_or(|t| t.group() != 0)
    }

    /// Looks in which stage each session is, and keeps it with the session (`Session::stays`), at the unix
    /// time `now`.
    fn track(&mut self, now: u64) {
        let stages = self.stages();
        for i in 0..self.sessions.len() {
            let s = &self.sessions[i];
            let stage = stages.get(&s.id).copied();
            let closed: HashSet<u64> = s.tasks.iter().map(|t| t.0).collect();
            let closed: HashSet<u64> = closed
                .into_iter()
                .filter(|t| self.is_closed(s, *t))
                .collect();
            let open = |s: &Session| -> Vec<u64> {
                let all = s.tasks.iter().map(|t| t.0);
                all.filter(|t| !closed.contains(t)).collect()
            };
            let mut on: Vec<(Stage, u64)> = Vec::new();
            on.extend(stage.map(|x| (x, ALL)));
            match stage {
                Some(Stage::Groom) => {
                    on.extend(s.groomings.iter().map(|g| (Stage::Groom, g.id)));
                }
                Some(Stage::Plan) => {
                    on.extend(open(s).into_iter().map(|t| (Stage::Plan, t)));
                    // the drafts of the plan are groomed beside it
                    let mine = self.drafts.iter().filter(|d| d.session == s.id);
                    let mine: Vec<u64> = mine.filter(|d| d.said.is_none()).map(|d| d.id).collect();
                    on.extend(mine.first().map(|_| (Stage::Groom, ALL)));
                    on.extend(mine.iter().map(|d| (Stage::Groom, *d)));
                }
                Some(Stage::Implement) => {
                    let works = |t: &&(u64, Status)| {
                        matches!(t.1, Status::Working | Status::Blocked) && !closed.contains(&t.0)
                    };
                    let all = s.tasks.iter().filter(works);
                    on.extend(all.map(|t| (Stage::Implement, t.0)));
                }
                Some(Stage::Finalize) => {
                    let all = s.stays.iter().filter(|r| r.task != ALL);
                    let all = all.filter(|r| r.stage == Stage::Implement);
                    on.extend(all.map(|r| (Stage::Finalize, r.task)));
                }
                None => {}
            }
            let run = self.runs.iter().find(|r| Some(r.n) == s.run);
            let failed = run.is_some_and(|r| r.state == RunState::Failed);
            let asked = s.ended.is_none() && self.asks_the_end(s);
            let past = asked || matches!(stage, Some(Stage::Implement | Stage::Finalize));
            let (planned, ended) = (s.saved.is_some(), s.ended.is_some());
            let left = !open(s).is_empty();
            let groomed: Vec<u64> = {
                let all = s.stays.iter().filter(|r| r.stage == Stage::Groom && r.done);
                all.map(|r| r.task).collect()
            };
            let done = |of: Stage, task: u64| match of {
                Stage::Groom => task == ALL && !groomed.is_empty(),
                Stage::Plan => planned || past,
                Stage::Implement if task != ALL => closed.contains(&task),
                Stage::Implement => asked || stage == Some(Stage::Finalize) || ended && !left,
                Stage::Finalize => ended && !failed,
            };
            // reported done, and never worked before
            let reported = s.tasks.iter().filter(|t| t.1 == Status::Done).map(|t| t.0);
            let of = |t: &u64| progress::row(&s.stays, Stage::Implement, *t).is_none();
            let known = progress::row(&s.stays, Stage::Implement, ALL).is_some();
            let told: Vec<u64> = reported.clone().filter(|t| known && of(t)).collect();
            // the session closed them, now or before; what is closed after its end is the work of another one
            let mine = closed.iter().copied().filter(|_| !ended);
            let mine: HashSet<u64> = reported.chain(mine).collect();
            let s = &mut self.sessions[i];
            for t in told {
                progress::enter(&mut s.stays, Stage::Implement, t, now);
            }
            for (stage, task) in &on {
                progress::enter(&mut s.stays, *stage, *task, now);
            }
            progress::leave(&mut s.stays, &on, now, done);
            // a task is closed when the owner said how the session ends, after its implementation was over
            let rows = s.stays.iter_mut();
            let rows = rows.filter(|r| r.stage == Stage::Implement && r.end.is_some());
            for r in rows.filter(|r| mine.contains(&r.task)) {
                r.done = true;
            }
            // a result the owner did not take is no grooming
            s.stays
                .retain(|r| r.stage != Stage::Groom || r.done || r.end.is_none());
            progress::finish(&mut s.steps, |t| closed.contains(&t));
            // the last step has no next one that ends it
            let over = progress::row(&s.stays, Stage::Implement, ALL);
            if over.is_some_and(|r| r.done && r.end.is_some()) {
                let now = s.steps.iter_mut().filter(|x| x.state == StepState::Now);
                now.for_each(|x| x.state = StepState::Done);
            }
        }
    }

    /// How far each session is, by its id, and each task: the look of the four stages, for a session with its
    /// times and the steps of its plan, for a task with the sessions that were in the stage with it.
    /// A session of a version that did not keep the stages has none.
    fn progress_json(
        &self,
        nexts: &HashMap<u64, &'static str>,
    ) -> [HashMap<u64, serde_json::Value>; 2] {
        let stages = self.stages();
        let mut looks: HashMap<u64, [Look; 4]> = HashMap::new();
        let mut all = HashMap::new();
        for s in self.sessions.iter().filter(|s| !s.stays.is_empty()) {
            let run = self.runs.iter().find(|r| Some(r.n) == s.run);
            let failed = run.is_some_and(|r| r.state == RunState::Failed);
            let mut last = s.stays.iter().filter(|r| r.task == ALL && !r.done);
            let grooms = |x: GroomState| s.groomings.iter().any(|g| g.state == x);
            let lost = grooms(GroomState::Failed) && !grooms(GroomState::Ready);
            let failed = match failed {
                true => last.next_back().map(|r| r.stage),
                false => lost.then_some(Stage::Groom),
            };
            let mut planners = self.planners.iter();
            let planner = planners.find(|p| s.claude.as_ref() == Some(&p.claude));
            let asks = s.ended.is_none() && planner.is_some_and(|p| !p.asked().is_empty());
            let next = nexts.get(&s.id).and_then(|n| Stage::of_next(n));
            let now = stages.get(&s.id).copied();
            let over = s.ended.is_some();
            let mut of = progress::looks(&s.stays, now, next, asks, failed, over);
            if self
                .drafts
                .iter()
                .any(|d| d.session == s.id && d.said.is_none())
            {
                of[0] = Look::Now;
            }
            looks.insert(s.id, of);
            let row = |(stage, look): (Stage, Look)| {
                let r = progress::row(&s.stays, stage, ALL);
                let (at, end) = r.map_or((0, 0), |r| (r.at, r.end.unwrap_or(0)));
                serde_json::json!([look.name(), at, end, r.map_or(0, |r| r.secs)])
            };
            let rows = Stage::ALL.into_iter().zip(of).map(row);
            let steps = self.steps_of(s);
            let step = |x: &Step| serde_json::json!({"text": x.text, "tasks": x.tasks, "state": x.state.name()});
            all.insert(
                s.id,
                serde_json::json!({
                    "stages": rows.collect::<Vec<_>>(),
                    "steps": steps.iter().map(step).collect::<Vec<_>>(),
                }),
            );
        }
        let mut ids: BTreeSet<u64> = BTreeSet::new();
        for s in &self.sessions {
            ids.extend(s.stays.iter().map(|r| r.task).filter(|t| *t != ALL));
            if looks.contains_key(&s.id) {
                ids.extend(s.tasks.iter().map(|t| t.0));
            }
        }
        let tasks = ids.into_iter().filter_map(|id| {
            let of = self.task_looks(id, &looks);
            let of = of.map(|(look, all)| serde_json::json!([look.name(), all]));
            self.known(id)
                .then(|| (id, serde_json::Value::from_iter(of)))
        });
        [all, tasks.collect()]
    }

    /// The steps of the session as they are drawn: the ones of its plan, else its tasks, once it has a plan.
    fn steps_of(&self, s: &Session) -> Vec<Step> {
        if !s.steps.is_empty() {
            return s.steps.clone();
        }
        let planned = progress::row(&s.stays, Stage::Plan, ALL).is_some_and(|r| r.done);
        if !planned && progress::row(&s.stays, Stage::Implement, ALL).is_none() {
            return Vec::new();
        }
        let of = |t: &(u64, Status)| {
            let task = self.task(t.0)?;
            let state = match t.1 {
                Status::Working | Status::Blocked => StepState::Now,
                _ if self.is_closed(s, t.0) => StepState::Done,
                _ => StepState::Todo,
            };
            // the answered questions of the plan are no work
            let work = task.kind != Kind::Question || t.1 != Status::Pending;
            let text = bare_title(&task.title).to_string();
            let tasks = vec![t.0];
            work.then_some(Step { text, tasks, state })
        };
        s.tasks.iter().filter_map(of).collect()
    }

    /// How far the task is in each stage, and the sessions that were in the stage with it, the newest first: the id of
    /// each, when it began and when it ended (0 while it goes on).
    fn task_looks(&self, id: u64, looks: &HashMap<u64, [Look; 4]>) -> [TaskLook; 4] {
        let all = |stage: Stage| {
            let of = |s: &Session| Some((progress::row(&s.stays, stage, id)?.clone(), s.id));
            let mut all: Vec<(Stay, u64)> = self.sessions.iter().filter_map(of).collect();
            all.sort_by_key(|(r, _)| std::cmp::Reverse((r.end.is_none(), r.at)));
            all
        };
        let has = attached(id, &self.sessions).map(|s| s.id);
        let open = self.task(id).is_some_and(|t| t.group() == 0);
        let rows = Stage::ALL.map(all);
        let later = |s: Stage| {
            let mut all = Stage::ALL.into_iter().zip(&rows);
            all.any(|(x, r)| x > s && !r.is_empty())
        };
        let grooms = self.sessions.iter().flat_map(|s| &s.groomings);
        let grooms = grooms.filter(|g| g.id == id).map(|g| g.state).next();
        let look = |stage: Stage| {
            let at = stage as usize;
            let of = |session: u64| looks.get(&session).map(|l| l[at]);
            if let Some(state) = grooms.filter(|_| stage == Stage::Groom) {
                return match state {
                    GroomState::Runs | GroomState::Writing => Look::Now,
                    GroomState::Ready => Look::Waits,
                    GroomState::Failed => Look::Failed,
                };
            }
            // its session waits for the owner in this stage, with all its open tasks
            let waits = has.filter(|g| open && of(*g) == Some(Look::Waits));
            if let Some(session) = waits.filter(|_| stage != Stage::Groom) {
                if stage != Stage::Finalize || rows[at].iter().any(|r| r.1 == session) {
                    return Look::Waits;
                }
            }
            match rows[at].first() {
                Some((r, session)) if r.end.is_none() => of(*session).unwrap_or(Look::Now),
                Some(_) if rows[at].iter().any(|(r, _)| r.done) => Look::Done,
                Some((_, session)) if of(*session) == Some(Look::Failed) => Look::Failed,
                Some(_) if open => Look::Todo,
                _ if later(stage) || !open => Look::Skipped,
                _ => Look::Todo,
            }
        };
        Stage::ALL.map(|stage| {
            let all = rows[stage as usize].iter();
            let all = all.map(|(r, session)| (*session, r.at, r.end.unwrap_or(0)));
            (look(stage), all.collect())
        })
    }

    /// The agent works the step `n` of the plan of the session now.
    fn step(&mut self, session: u64, n: &str) -> Result<(), No> {
        let n: usize = n
            .trim()
            .parse()
            .map_err(|_| "body is the number of a step")?;
        let s = self.running(session)?;
        let closed: Vec<u64> = s.tasks.iter().map(|t| t.0).collect();
        let closed: Vec<u64> = closed
            .into_iter()
            .filter(|t| self.is_closed(s, *t))
            .collect();
        let s = self.sessions.iter_mut().find(|s| s.id == session);
        let s = s.ok_or("no such session")?;
        if s.steps.is_empty() {
            return Err("the plan of the session has no list `## Steps`".into());
        }
        if !progress::go(&mut s.steps, n, |t| closed.contains(&t)) {
            let why = format!("the plan has the steps 1 to {}", s.steps.len());
            return Err(No::Refused(why));
        }
        s.at = now();
        Ok(())
    }

    /// The steps of the plan the Claude Code session `claude` made: the session `session` has them now. `keys`
    /// says which task a proposal of the plan became.
    fn takes_steps(&mut self, claude: &str, session: u64, keys: &[(String, u64)]) {
        let text = self.planner(claude).map(|p| p.text.clone());
        let Some(text) = text.filter(|t| !t.trim().is_empty()) else {
            return;
        };
        let steps = progress::steps(&text, keys);
        if let Some(s) = self.sessions.iter_mut().find(|s| s.id == session) {
            s.steps = steps;
        }
    }

    /// Looks how far each session is, and makes the calls of the hooks for the points that were
    /// reached since the last look; `run_hooks` starts them.
    fn points(&mut self) {
        let now = self.phases();
        self.progress.retain(|id, _| now.iter().any(|n| n.0 == *id));
        for (id, phase) in now {
            if let Some(point) = self.progress.entry(id).or_default().go(phase) {
                self.reached(id, point);
            }
        }
    }

    /// The session `id` reached the point: a call for each hook that runs there. One that runs goes
    /// on, and the newest point waits for it.
    fn reached(&mut self, id: u64, point: Point) {
        let Some(s) = self.sessions.iter().find(|s| s.id == id) else {
            return;
        };
        if !self.starter.hooks {
            return;
        }
        let home = self.home.as_deref();
        let entries = home.map(index::read).unwrap_or_default();
        let (all, broken) = session_hook::find(&s.root, home, &entries);
        for b in broken {
            if self.broken.insert(b.clone()) {
                eprintln!("tf ui: {b}");
            }
        }
        // the one that grooms is called for each task (`ask_groom`)
        let on = |h: &(Hook, Option<String>)| {
            let own = point == Point::Grooming && h.0.name == groom::GROOM;
            h.1.is_none() && h.0.on.contains(&point) && !own
        };
        for (hook, _) in all.into_iter().filter(on) {
            let mut calls = self.calls.iter_mut();
            match calls.find(|c| c.session == id && c.task.is_none() && c.hook.name == hook.name) {
                Some(c) if c.runs => c.next = Some((hook, point)),
                Some(c) => (c.hook, c.point) = (hook, point),
                None => {
                    let n = self.number();
                    self.calls.push(Call {
                        n,
                        session: id,
                        task: None,
                        hook,
                        point,
                        runs: false,
                        next: None,
                    });
                }
            }
        }
    }

    /// What the call `n` needs: its hook, what it reads and the folder it runs in. None when its
    /// session is gone.
    fn call_of(&self, n: u64) -> Option<(Hook, String, PathBuf)> {
        let c = self.calls.iter().find(|c| c.n == n)?;
        let s = self.sessions.iter().find(|s| s.id == c.session)?;
        let plan = self.plans.iter().find(|(g, _)| *g == s.id);
        if let Some(id) = c.task {
            let g = s.groomings.iter().find(|g| g.id == id)?;
            let mut read = self.grooming_input(id, g.kind)?;
            (read.last, read.words) = (g.last.clone(), g.words.clone());
            let text = read.text();
            let mut hook = c.hook.clone();
            if !g.model.is_empty() {
                hook.model = g.model.clone();
            }
            return Some((hook, text, s.root.clone()));
        }
        let words = |t: &Task| {
            let title = bare_title(&t.title).to_string();
            (t.id.unwrap_or(0).to_string(), title, t.description())
        };
        let tasks = s.tasks.iter().filter_map(|t| self.task(t.0)).map(words);
        // a groomed task is read as it will be written
        let reworks = plan.iter().flat_map(|(_, p)| &p.drafts);
        let reworks: Vec<_> = reworks.filter(|_| !s.groomings.is_empty()).collect();
        let tasks =
            tasks.map(
                |(id, title, desc)| match reworks.iter().find(|d| d.id.to_string() == id) {
                    Some(d) => (id, d.title.clone(), d.desc.clone()),
                    None => (id, title, desc),
                },
            );
        let proposed = plan.iter().flat_map(|(_, p)| p.standing());
        let proposed = proposed.map(|p| (p.key.clone(), p.title.clone(), p.desc.clone()));
        let planner = self
            .planners
            .iter()
            .find(|p| s.claude.as_ref() == Some(&p.claude) && !p.text.is_empty());
        let saved = s.saved.as_ref().map(|p| p.text.clone());
        let input = Input {
            tasks: tasks.chain(proposed).collect(),
            plan: planner
                .map(|p| p.text.clone())
                .or(saved)
                .unwrap_or_default(),
            log: self.said(s).unwrap_or_default(),
            title: s.title.clone(),
            summary: s.summary.clone(),
        };
        let text = input.text(c.point);
        // the one that recommends a model reads which there are, behind the line with the point
        let text = match text.split_once('\n') {
            Some((point, rest)) if c.hook.name == groom::MODELS => {
                let text = format!("{point}\n\n{}{rest}", models::text());
                service::cut(&text, session_hook::MOST)
            }
            _ => text,
        };
        Some((c.hook.clone(), text, s.root.clone()))
    }

    /// The call `n` is over: its answer goes to its session, and what it used to the statistics. True
    /// when a point came meanwhile, for which it runs again. The answer for a session that is gone is
    /// dropped.
    fn called(&mut self, n: u64, said: Result<HookSaid, String>) -> bool {
        let Some(at) = self.calls.iter().position(|c| c.n == n) else {
            return false;
        };
        let Call {
            session,
            task,
            hook,
            point,
            next,
            ..
        } = self.calls[at].clone();
        let Some(i) = self.sessions.iter().position(|s| s.id == session) else {
            self.calls.remove(at);
            return false;
        };
        if let Some(id) = task {
            self.groom_said(session, id, &said);
        }
        self.sessions[i].hears(&hook.name, point, said);
        match next {
            Some((hook, point)) => {
                let c = &mut self.calls[at];
                (c.hook, c.point, c.next) = (hook, point, None);
                true
            }
            None => {
                self.calls.remove(at);
                false
            }
        }
    }

    /// The tasks `ids` with their marks as they are now, sorted; the ones no file has are left out.
    fn marks(&self, ids: &[u64]) -> Vec<(u64, String)> {
        let ids: BTreeSet<u64> = ids.iter().copied().collect();
        let mark = |id: u64| Some((id, self.task(id)?.mark()));
        ids.into_iter().filter_map(mark).collect()
    }

    /// The owner is about to have the tasks `ids` planned: the hooks of the point `groom` look at them.
    /// Tasks that were looked at and are as they were then need no new look, unless it failed.
    fn groom(&mut self, shared: &Arc<Shared>, ids: &[u64]) {
        let tasks = self.marks(ids);
        let root = tasks.first().and_then(|t| self.owner(t.0));
        let Some(root) = root.map(Path::to_path_buf) else {
            return;
        };
        if !self.starter.hooks {
            return;
        }
        let known = self.grooms.iter().rev().find(|g| g.tasks == tasks).cloned();
        let known = known.filter(|g| g.said.iter().all(|s| s.1.is_ok()));
        let n = self.number();
        if let Some(g) = known {
            // one that went to a session, and whose tasks are free again: its answer is counted there
            let again = (g.session.is_some() && g.runs.is_empty()).then(|| Groom {
                n,
                said: Vec::from_iter(g.said.iter().cloned().map(|(name, said)| {
                    let free = |s: HookSaid| HookSaid {
                        text: s.text,
                        cost: Some(0),
                        ..HookSaid::default()
                    };
                    (name, said.map(free))
                })),
                session: None,
                ..g.clone()
            });
            if g.session.is_none() || again.is_some() {
                self.grooms.extend(again);
                return;
            }
        }
        let home = self.home.as_deref();
        let entries = home.map(index::read).unwrap_or_default();
        let (hooks, _) = session_hook::find(&root, home, &entries);
        let on = |h: &(Hook, Option<String>)| h.1.is_none() && h.0.on.contains(&Point::Groom);
        let hooks: Vec<Hook> = hooks.into_iter().filter(on).map(|h| h.0).collect();
        if hooks.is_empty() {
            return;
        }
        let input = self.groom_input(&tasks, &root).text();
        self.grooms
            .retain(|g| g.tasks != tasks || g.session.is_some());
        self.grooms.push(Groom {
            n,
            tasks,
            runs: hooks.iter().map(|h| h.name.clone()).collect(),
            said: Vec::new(),
            session: None,
        });
        let old = self.grooms.len().saturating_sub(MOST_GROOMS);
        self.grooms.drain(..old);
        for hook in hooks {
            let (shared, input, root) = (Arc::clone(shared), input.clone(), root.clone());
            let path = self.starter.path.clone();
            thread::spawn(move || {
                let prompt = (hook.prompt.as_str(), hook.model.as_str());
                let said = service::call(prompt, input, &root, path.as_deref(), service::LIMIT);
                let mut st = shared.state.lock().unwrap();
                st.groomed(n, &hook.name, said);
                st.render_and_tell(&shared);
                // the agent that waits for the guess is woken also when the picture is the same
                shared.changed.notify_all();
            });
        }
    }

    /// The tags of the project `root` with what they mean, the ones without a description too.
    fn tags_of(&self, root: &Path) -> BTreeMap<String, String> {
        let mut tags: BTreeMap<String, String> = BTreeMap::new();
        for s in self.sources.iter().filter(|s| s.root == root) {
            let used = s.doc.tasks.iter().flat_map(|t| &t.tags);
            tags.extend(used.map(|t| (t.clone(), String::new())));
            tags.extend(s.tags.clone());
        }
        tags
    }

    /// Starts the grooming of the tasks `ids` that may be groomed, with `model` (`groom_model`): in one new session for
    /// the ones of a project. An open task is groomed again only with `words` of the owner that say what to change, and
    /// any other one only without. Returns the ids of the sessions.
    fn start_grooming(&mut self, ids: &[u64], model: &str, words: &str) -> Vec<u64> {
        self.refresh();
        let mut new: Vec<(PathBuf, u64)> = Vec::new();
        for &id in ids {
            let Some(t) = self.task(id) else { continue };
            let (Some(pic), kind) = (t.pic, t.kind) else {
                continue;
            };
            let may = groomable(pic, kind, id, &self.sessions, &self.runs);
            if !may || (pic == Pic::Todo) == words.is_empty() {
                continue;
            }
            let Some(root) = self.owner(id).map(Path::to_path_buf) else {
                continue;
            };
            self.take_from(&[id], &[]);
            let key = match new.iter().find(|g| g.0 == root) {
                Some((_, key)) => *key,
                None => {
                    let key = self.next_id();
                    self.sessions.push(Session {
                        id: key,
                        root: root.clone(),
                        ..Session::default()
                    });
                    new.push((root, key));
                    key
                }
            };
            self.groom_in(key, id, model, words);
        }
        self.count_logs();
        new.into_iter().map(|g| g.1).collect()
    }

    /// The session `session` grooms the task `id` too, with `model` and the `words` of the owner.
    fn groom_in(&mut self, session: u64, id: u64, model: &str, words: &str) {
        let of = self.task(id).and_then(|t| Some((t.pic?, t.kind, t.mark())));
        let n = self.number();
        let s = self.sessions.iter_mut().find(|s| s.id == session);
        let (Some((pic, kind, mark)), Some(s)) = (of, s) else {
            return;
        };
        s.at = now();
        s.tasks.push((id, Status::Pending));
        s.groomings.push(Grooming {
            id,
            state: GroomState::Runs,
            n,
            mark,
            pic,
            model: model.into(),
            last: String::new(),
            words: words.into(),
            verdict: String::new(),
            why: String::new(),
            kind,
            fits: None,
            failed: String::new(),
        });
        self.ask_groom(session, id);
    }

    /// The id of a new session: one more than the highest so far. The id of a task is a unix time, far above.
    fn next_id(&mut self) -> u64 {
        self.last_id = self.coming_id();
        self.last_id
    }

    /// The id the next new session gets.
    fn coming_id(&self) -> u64 {
        let there = self.sessions.iter().map(|s| s.id).max().unwrap_or(0);
        there.max(self.last_id) + 1
    }

    /// Takes out what is left of the session `id`.
    fn forget(&mut self, id: u64) {
        self.sessions.retain(|s| s.id != id);
        self.progress.remove(&id);
        self.calls.retain(|c| c.session != id);
        self.plans.retain(|(g, _)| *g != id);
    }

    /// Calls the hook that grooms for the task `id` of the session `session`.
    fn ask_groom(&mut self, session: u64, id: u64) {
        let Some(s) = self.sessions.iter().find(|s| s.id == session) else {
            return;
        };
        let home = self.home.as_deref();
        let entries = home.map(index::read).unwrap_or_default();
        let (all, _) = session_hook::find(&s.root, home, &entries);
        let grooms = |h: &(Hook, Option<String>)| {
            h.1.is_none() && h.0.name == groom::GROOM && h.0.on.contains(&Point::Grooming)
        };
        let hook = all.into_iter().find(|h| grooms(h) && self.starter.hooks);
        let Some((hook, _)) = hook else {
            return self.groom_failed(session, id, NO_GROOM);
        };
        let n = self.number();
        self.calls.push(Call {
            n,
            session,
            task: Some(id),
            hook,
            point: Point::Grooming,
            runs: false,
            next: None,
        });
    }

    /// The grooming of the task `id` in the session `session`.
    fn grooming(&mut self, session: u64, id: u64) -> Option<&mut Grooming> {
        let mut all = self.sessions.iter_mut();
        let s = all.find(|s| s.id == session && s.ended.is_none())?;
        s.groomings.iter_mut().find(|g| g.id == id)
    }

    /// The rework of the task `id` in the grooming `session`.
    fn rework(&self, session: u64, id: u64) -> Option<&plan::Rework> {
        let of = self.plans.iter().find(|(g, _)| *g == session)?;
        of.1.drafts.iter().find(|d| d.id == id)
    }

    /// Takes the rework of the task `id` out of the plan of the session `session`, with the questions of its
    /// grooming.
    fn drop_rework(&mut self, session: u64, id: u64) {
        if let Some((_, p)) = self.plans.iter_mut().find(|(g, _)| *g == session) {
            p.drafts.retain(|d| d.id != id);
            let name = groom_asks(id);
            p.questions.retain(|q| !q.text.starts_with(&name));
        }
        self.plans.retain(|(g, p)| *g != session || !p.is_empty());
    }

    /// The questions of the grooming of the task `id` that the owner answered, each with the answer.
    fn groom_answers(&self, session: u64, id: u64) -> Vec<(String, String)> {
        let name = groom_asks(id);
        let of = self.plans.iter().filter(|(g, _)| *g == session);
        let all = of.flat_map(|(_, p)| &p.questions).filter_map(|q| {
            let answer = q.answer.as_deref()?.split_whitespace();
            let answer = answer.collect::<Vec<_>>().join(" ");
            Some((q.text.strip_prefix(&name)?.to_string(), answer))
        });
        all.collect()
    }

    fn groom_failed(&mut self, session: u64, id: u64, why: &str) {
        self.drop_rework(session, id);
        if let Some(g) = self.grooming(session, id) {
            (g.state, g.failed) = (GroomState::Failed, why.into());
        }
    }

    /// What the call that grooms the task `id` of the type `kind` reads.
    fn grooming_input(&self, id: u64, kind: Kind) -> Option<groom::Task> {
        let card = groom_card;
        let all = || self.sources.iter().flat_map(|s| &s.doc.tasks);
        let task = self.task(id)?;
        let root = self.owner(id)?;
        // a link stands on either side: the graph is the union of both
        let linked = |own: &[u64], theirs: &dyn Fn(&Task) -> &[u64]| -> Vec<groom::Card> {
            let of = |t: &&Task| t.id.is_some_and(|x| own.contains(&x)) || theirs(t).contains(&id);
            all().filter(of).map(card).collect()
        };
        let project = self.sources.iter().filter(|x| x.root == root);
        let others = project.flat_map(|x| &x.doc.tasks);
        let others = others.filter(|t| t.id != Some(id));
        Some(groom::Task {
            task: card(task),
            kind,
            last: String::new(),
            words: String::new(),
            blockers: linked(&task.blocked_by, &|t| &t.blocking),
            blocks: linked(&task.blocking, &|t| &t.blocked_by),
            causes: linked(&task.causes, &|_| &[]),
            tags: self.tags_of(root),
            others: others.map(card).collect(),
        })
    }

    /// The answer of the hook about the task `id`, or None for one that says nothing of use. With `whole`
    /// it is over, else it is what is complete so far.
    fn read_groomed(&self, id: u64, answer: &str, whole: bool) -> Option<Groomed> {
        let tags = self.tags_of(self.owner(id)?);
        let tag = |t: &str| tags.contains_key(t);
        let task = |x: u64| self.known(x);
        let mut all = match whole {
            true => Groomed::read(answer, id, tag, task)?,
            false => Groomed::unfinished(answer, id, tag, task),
        };
        // what the task has already is nothing to add, and dropping it would do nothing
        if let Some(t) = self.task(id) {
            let links = &mut all.links;
            links.tags.retain(|x| !t.tags.contains(x));
            let of = |x: &u64| self.task(*x);
            let (after, before) = (&t.blocked_by, &t.blocking);
            links
                .after
                .retain(|x| !after.contains(x) && of(x).is_none_or(|o| !o.blocking.contains(&id)));
            links.before.retain(|x| {
                !before.contains(x) && of(x).is_none_or(|o| !o.blocked_by.contains(&id))
            });
            links.cause.retain(|x| !t.causes.contains(x));
            if whole {
                all.desc = images::keep(&t.description(), &all.desc);
            }
        }
        Some(all)
    }

    /// What the hook said so far of the task `id` as a rework of it; None while it says nothing.
    fn rework_from(&self, id: u64, all: &Groomed, kind: Kind) -> Option<plan::Rework> {
        let was = self.task(id).map(|t| bare_title(&t.title).to_string());
        let bare = all.links.is_empty() && all.title.is_empty() && all.desc.is_empty();
        (!bare).then(|| all.rework(&was.unwrap_or_default(), kind))
    }

    /// Makes what the hook said so far of the task `id` its rework; true when that changed something.
    fn show_groomed(&mut self, session: u64, id: u64, all: &Groomed) -> bool {
        let kind = self
            .grooming(session, id)
            .map(|g| g.kind)
            .unwrap_or_default();
        match self.rework_from(id, all, kind) {
            Some(new) if self.rework(session, id) != Some(&new) => {
                self.plan_event(session, plan::Event::Prepare(new)).is_ok()
            }
            _ => false,
        }
    }

    /// The first step of a planning: the drafts of the session `session` are groomed by the hook `groom`, each
    /// once as it is now, while the agent starts. `run_hooks` makes the calls.
    fn groom_drafts(&mut self, session: u64) {
        let on = |g: u64| {
            let mut all = self.sessions.iter();
            all.any(|s| s.id == g && s.ended.is_none())
        };
        let gone: Vec<u64> = self.drafts.iter().map(|d| d.session).collect();
        let gone: Vec<u64> = gone.into_iter().filter(|g| !on(*g)).collect();
        self.drafts.retain(|d| !gone.contains(&d.session));
        let of = self.sessions.iter().find(|s| s.id == session);
        let Some(s) = of.filter(|_| self.starter.hooks) else {
            return;
        };
        let new = s.tasks.iter().filter_map(|(id, _)| {
            let t = self.task(*id)?;
            let draft = t.pic == Some(Pic::Draft) && t.kind != Kind::Job;
            let mark = t.mark();
            let mut had = self.drafts.iter();
            let had = had.any(|d| d.session == session && d.id == *id && d.mark == mark);
            (draft && !had).then_some((*id, mark, t.kind))
        });
        let new: Vec<(u64, String, Kind)> = new.collect();
        if new.is_empty() {
            return;
        }
        let home = self.home.as_deref();
        let entries = home.map(index::read).unwrap_or_default();
        let (hooks, _) = session_hook::find(&s.root, home, &entries);
        let hook = hooks
            .into_iter()
            .find(|h| h.1.is_none() && h.0.name == groom::GROOM);
        let Some((hook, _)) = hook else { return };
        let off = !hook.on.contains(&Point::Grooming);
        for (id, mark, kind) in new {
            self.drafts.retain(|d| d.session != session || d.id != id);
            let n = self.number();
            self.drafts.push(DraftLook {
                n,
                session,
                id,
                mark,
                kind,
                hook: hook.clone(),
                begun: off,
                shown: None,
                said: off.then(|| Err(NO_GROOM.into())),
            });
        }
    }

    /// Puts what the grooming `n` of a draft says in the plan of its session, or takes it out with None. True
    /// when that changed something. The word of the agent stands, and so does a draft that was changed since.
    fn show_draft(&mut self, n: u64, all: Option<&Groomed>) -> bool {
        let Some(at) = self.drafts.iter().position(|d| d.n == n) else {
            return false;
        };
        let d = self.drafts[at].clone();
        let same = self.task(d.id).is_some_and(|t| t.mark() == d.mark);
        let plan = self.plans.iter_mut().find(|(g, _)| *g == d.session);
        let now = plan
            .as_ref()
            .and_then(|(_, p)| p.drafts.iter().find(|x| x.id == d.id));
        if now != d.shown.as_ref() {
            return false;
        }
        let Some(all) = all.filter(|_| same) else {
            if let Some((_, p)) = plan {
                p.drafts.retain(|x| x.id != d.id);
            }
            self.plans.retain(|(_, p)| !p.is_empty());
            self.drafts[at].shown = None;
            return d.shown.is_some();
        };
        let new = self.rework_from(d.id, all, d.kind);
        let Some(new) = new.filter(|x| d.shown.as_ref() != Some(x)) else {
            return false;
        };
        let e = plan::Event::Prepare(new.clone());
        if self.plan_event(d.session, e).is_err() {
            return false;
        }
        self.drafts[at].shown = Some(new);
        true
    }

    /// The call `n` that grooms a draft wrote `answer` so far. True when there is something new.
    fn draft_hears(&mut self, n: u64, answer: &str) -> bool {
        let id = self.drafts.iter().find(|d| d.n == n).map(|d| d.id);
        let all = id.and_then(|id| self.read_groomed(id, answer, false));
        all.is_some_and(|all| self.show_draft(n, Some(&all)))
    }

    /// The call `n` that grooms a draft is over. What it used goes to its session.
    fn draft_said(&mut self, n: u64, said: Result<HookSaid, String>) {
        self.refresh();
        let Some(d) = self.drafts.iter().find(|d| d.n == n) else {
            return;
        };
        let (session, id) = (d.session, d.id);
        let told = said.clone();
        let all = said.as_ref().map_err(Clone::clone).and_then(|said| {
            let all = self.read_groomed(id, &said.text, true);
            all.ok_or(groom::NOT_GROOMED.to_string())
        });
        if let Some(s) = self.sessions.iter_mut().find(|s| s.id == session) {
            s.hears(groom::GROOM, Point::Grooming, said);
        }
        self.groomed_for(session, id, &told);
        if all.is_ok() {
            self.did_groom(session, id);
        }
        self.show_draft(n, all.as_ref().ok());
        if let Some(d) = self.drafts.iter_mut().find(|d| d.n == n) {
            d.said = Some(all);
        }
    }

    /// `tf plan groomed`: what the grooming made of each draft of the session `session`, or why there is nothing.
    fn groomed_text(&self, session: u64) -> String {
        let title = |id: u64| {
            self.task(id)
                .map_or(String::new(), |t| bare_title(&t.title).into())
        };
        let one = |d: &DraftLook| match &d.said {
            None => format!(
                "## {}\n\nstill groomed: ask again, or prepare it yourself\n",
                d.id
            ),
            Some(Err(why)) => format!("## {}\n\nnot groomed: {why}\n", d.id),
            Some(Ok(all)) => all.text(d.kind, title),
        };
        let mine = self.drafts.iter().filter(|d| d.session == session);
        mine.map(one).collect::<Vec<_>>().join("\n")
    }

    /// The call `n` of the hook that grooms wrote `answer` so far. True when there is something new.
    fn groom_hears(&mut self, n: u64, answer: &str) -> bool {
        let of = self.calls.iter().find(|c| c.n == n);
        let Some((session, id)) = of.and_then(|c| Some((c.session, c.task?))) else {
            return false;
        };
        let runs = self.grooming(session, id).map(|g| g.state) == Some(GroomState::Runs);
        let all = runs.then(|| self.read_groomed(id, answer, false));
        all.flatten()
            .is_some_and(|x| self.show_groomed(session, id, &x))
    }

    /// The hook that grooms the task `id` is done.
    fn groom_said(&mut self, session: u64, id: u64, said: &Result<HookSaid, String>) {
        if self.grooming(session, id).map(|g| g.state) != Some(GroomState::Runs) {
            return;
        }
        self.groomed_for(session, id, said);
        let all = match said {
            Ok(said) => self.read_groomed(id, &said.text, true),
            Err(why) => return self.groom_failed(session, id, why),
        };
        let Some(all) = all else {
            return self.groom_failed(session, id, groom::NOT_GROOMED);
        };
        self.show_groomed(session, id, &all);
        // they are questions of the plan, as the ones an agent asks: the page draws and answers both in one way
        for o in &all.open {
            let choice = |label: &String| plan::Choice {
                label: label.clone(),
                desc: String::new(),
            };
            let _ = self.plan_event(
                session,
                plan::Event::Ask(plan::Question {
                    key: String::new(),
                    text: format!("{}{}", groom_asks(id), o.question),
                    answer: None,
                    header: String::new(),
                    options: o.options.iter().map(choice).collect(),
                    multi: false,
                    planned: true,
                }),
            );
        }
        let n = self.number();
        if let Some(g) = self.grooming(session, id) {
            let verdict = if g.pic == Pic::Backlog {
                all.verdict
            } else {
                String::new()
            };
            (g.state, g.n, g.verdict) = (GroomState::Ready, n, verdict);
            (g.why, g.fits) = (all.why, all.kind);
            g.failed.clear();
        }
    }

    /// The owner corrects the result: a title, a text, tags and links of theirs take its place.
    fn groom_edit(&mut self, session: u64, id: u64, d: plan::Rework) -> Result<(), String> {
        if self.grooming(session, id).ok_or("no such grooming")?.state != GroomState::Ready {
            return Err("there is no result to change now".into());
        }
        let links = d.after.iter().chain(&d.before).chain(&d.cause);
        let good = |a: &String| a.parse().is_ok_and(|x| x != id && self.known(x));
        if d.id != id || !links.clone().all(good) {
            return Err("a link names a task that is there, and not the task itself".into());
        }
        if d.title.trim().is_empty() {
            return Err("the title is missing".into());
        }
        d.tags.iter().try_for_each(|t| check_tag(t))?;
        let desc = groom::safe(&d.desc);
        let kind = d.kind;
        let e = plan::Event::Prepare(plan::Rework { desc, ..d });
        self.plan_event(session, e)?;
        if let Some(g) = self.grooming(session, id) {
            g.kind = kind;
        }
        Ok(())
    }

    /// The hook is asked again, with the answers to its questions, what the owner says to its last answer and
    /// with `model` (`groom_model`).
    fn groom_again(
        &mut self,
        session: u64,
        id: u64,
        words: &str,
        model: &str,
    ) -> Result<(), String> {
        self.refresh();
        let mark = self.task(id).map(Task::mark).ok_or(NO_TASK)?;
        let fits = self.grooming(session, id).and_then(|g| g.fits);
        let last = self.rework(session, id).map(|d| {
            serde_json::json!({"tags": d.tags, "after": d.after, "before": d.before, "cause": d.cause,
                "title": d.title, "description": d.desc, "type": fits.unwrap_or(d.kind).name()})
            .to_string()
        });
        let answers = self.groom_answers(session, id).into_iter();
        let mut said: Vec<String> = answers
            .map(|(q, a)| format!("You asked: {q}\nThe answer: {a}"))
            .collect();
        said.extend(Some(words.trim().to_string()).filter(|w| !w.is_empty()));
        let words = said.join("\n\n");
        let g = self.grooming(session, id).ok_or("no such grooming")?;
        if !matches!(g.state, GroomState::Ready | GroomState::Failed) {
            return Err("it is groomed now".into());
        }
        (g.state, g.mark) = (GroomState::Runs, mark);
        // what the owner asked of a call that failed is still asked
        let words = match words.as_str() {
            "" if g.last.is_empty() && last.is_none() => std::mem::take(&mut g.words),
            w => w.into(),
        };
        (g.last, g.words) = (last.unwrap_or_default(), words);
        g.model = model.into();
        (g.verdict, g.why) = (String::new(), String::new());
        g.fits = None;
        g.failed.clear();
        self.drop_rework(session, id);
        self.ask_groom(session, id);
        Ok(())
    }

    /// The owner does not want the result: the task stays as it is, and leaves the session.
    fn discard(&mut self, session: u64, id: u64) -> Result<(), &'static str> {
        let g = self.grooming(session, id).ok_or("no such session")?;
        if g.state == GroomState::Writing {
            return Err("it is written now");
        }
        self.groomed_out(session, id);
        let s = self.sessions.iter_mut().find(|s| s.id == session);
        let s = s.ok_or("no such session")?;
        s.tasks.retain(|t| t.0 != id);
        s.stays.retain(|r| r.task != id);
        let left = s.groomings.len();
        match s.tasks.is_empty() {
            true => self.forget(session),
            false => self.rest(session, left),
        }
        self.count_logs();
        Ok(())
    }

    /// The task `id` was groomed: the stage is done for it.
    fn did_groom(&mut self, session: u64, id: u64) {
        if let Some(s) = self.sessions.iter_mut().find(|s| s.id == session) {
            progress::enter(&mut s.stays, Stage::Groom, id, now()).done = true;
        }
    }

    /// The grooming of the task `id` took `secs` seconds of the service model.
    fn groomed_for(&mut self, session: u64, id: u64, said: &Result<HookSaid, String>) {
        let secs = said.as_ref().map_or(0, |s| s.secs);
        if let Some(s) = self.sessions.iter_mut().find(|s| s.id == session) {
            for task in [ALL, id] {
                progress::enter(&mut s.stays, Stage::Groom, task, now()).secs += secs;
            }
        }
    }

    /// The grooming of the task `id` is over: its entry, its rework and its call go.
    fn groomed_out(&mut self, session: u64, id: u64) {
        self.drop_rework(session, id);
        self.calls
            .retain(|c| c.session != session || c.task != Some(id));
        if let Some(s) = self.sessions.iter_mut().find(|s| s.id == session) {
            s.groomings.retain(|g| g.id != id);
        }
    }

    /// The session `session` grooms `left` more tasks; with none it ends.
    fn rest(&mut self, session: u64, left: usize) {
        if left == 0 {
            let _ = self.end(session);
        }
    }

    /// The owner accepts the result, and the answers the model did not work in go under its text, so that none is
    /// lost: `to` is `todo`, `backlog` or `rip`, a draft and an open task take `todo` only. Returns the
    /// folder, the arguments of `tf prepare` and the description it reads.
    fn groom_accept(
        &mut self,
        session: u64,
        id: u64,
        to: &str,
    ) -> Result<(PathBuf, Vec<String>, String), String> {
        self.refresh();
        let mark = self.task(id).map(Task::mark);
        let mut d = self.rework(session, id).cloned();
        if let Some(d) = d.as_mut() {
            for (i, (q, a)) in self.groom_answers(session, id).iter().enumerate() {
                let gap = if i == 0 { "\n\n" } else { "\n" };
                d.desc = format!("{}{gap}* {q} {a}", d.desc.trim_end());
            }
        }
        let root = self.owner(id).map(Path::to_path_buf).ok_or(NO_TASK)?;
        let g = self.grooming(session, id).ok_or("no such grooming")?;
        let d = d.filter(|_| g.state == GroomState::Ready);
        let d = d.ok_or("there is no result to accept now")?;
        if !(to == "todo" || g.pic == Pic::Backlog && ["backlog", "rip"].contains(&to)) {
            return Err("a draft becomes todo and a todo stays one; a task of the backlog todo, backlog or rip".into());
        }
        if mark.as_ref() != Some(&g.mark) {
            g.failed = "the task was changed since: groom it again".into();
            return Err(g.failed.clone());
        }
        (g.state, g.failed) = (GroomState::Writing, String::new());
        let mut args = vec!["prepare".to_string(), id.to_string()];
        args.extend(["--to", to].map(String::from));
        if to == "rip" && !g.why.is_empty() {
            args.extend(["--why".to_string(), g.why.clone()]);
        }
        // what the model says is never longer: the owner typed it, or it is the title the task has
        if d.title.chars().count() > TITLE {
            args.push("--long".into());
        }
        args.extend(["--title".to_string(), d.title]);
        for (name, all) in [
            ("-t", d.tags),
            ("--after", d.after),
            ("--before", d.before),
            ("--cause", d.cause),
        ] {
            if !all.is_empty() {
                args.push(name.into());
                args.extend(all);
            }
        }
        args.push(match d.kind {
            Kind::Bug => "--bug".into(),
            Kind::Question => "-q".into(),
            _ => "--task".into(),
        });
        if !d.desc.is_empty() {
            args.extend(["-d", "-"].map(String::from));
        }
        Ok((root, args, d.desc))
    }

    /// `tf prepare` is done: the task stays with the session, which rests when it grooms no other one; or the result
    /// waits again with what went wrong.
    fn groom_written(&mut self, session: u64, id: u64, done: &Result<(), String>) {
        let Some(g) = self.grooming(session, id) else {
            return;
        };
        if g.state != GroomState::Writing {
            return;
        }
        if let Err(why) = done {
            (g.state, g.failed) = (GroomState::Ready, why.clone());
            return;
        }
        self.refresh();
        self.did_groom(session, id);
        self.groomed_out(session, id);
        let Some(s) = self.sessions.iter().find(|s| s.id == session) else {
            return;
        };
        let (root, hooks, left) = (s.root.clone(), s.hooks.clone(), s.groomings.len());
        self.rest(session, left);
        let n = self.changes.last().map_or(1, |c| c.0 + 1);
        self.changes.push((n, root, vec![id]));
        // the recommendation is there when the list of `plan` opens: the tasks were looked at already
        let advice = hooks.iter().find(|h| h.name == groom::MODELS);
        let advice = advice.and_then(|h| Advice::of(&h.text, For::Planning));
        let s = self.sessions.iter().find(|s| s.id == session);
        let open = s.map_or(Vec::new(), |s| self.open_of(s));
        if let Some(a) = advice.filter(|_| left == 0 && !open.is_empty()) {
            let said = HookSaid {
                text: a.json().to_string(),
                cost: Some(0),
                ..HookSaid::default()
            };
            let (n, tasks) = (self.number(), self.marks(&open));
            self.grooms.push(Groom {
                n,
                tasks,
                runs: Vec::new(),
                said: vec![(groom::MODELS.into(), Ok(said))],
                session: None,
            });
        }
    }

    /// What the hooks read about the tasks of the project `root`.
    fn groom_input(&self, tasks: &[(u64, String)], root: &Path) -> groom::Input {
        let card = |t: &Task| groom::Card {
            id: t.id.unwrap_or(0),
            title: bare_title(&t.title).to_string(),
            state: t.pic.map_or("", Pic::name).into(),
            tags: t.tags.clone(),
            text: t.description(),
            note: String::new(),
        };
        let mine: Vec<&Task> = tasks.iter().filter_map(|t| self.task(t.0)).collect();
        let picked = |id: u64| tasks.iter().any(|t| t.0 == id);
        let blockers: BTreeSet<u64> = mine.iter().flat_map(|t| &t.blocked_by).copied().collect();
        let blockers = blockers.into_iter().filter(|id| !picked(*id));
        let blockers = blockers.filter_map(|id| self.task(id));
        let project = self.sources.iter().filter(|s| s.root == root);
        let others = project.flat_map(|s| &s.doc.tasks);
        let others = others.filter(|t| t.id.is_some_and(|id| !picked(id)));
        groom::Input {
            tasks: mine.into_iter().map(card).collect(),
            blockers: blockers.filter(|t| t.is_open()).map(card).collect(),
            tags: self.tags_of(root),
            others: others.map(card).collect(),
        }
    }

    /// The hook `name` of the look `n` answered: the session that has the tasks by now hears it.
    fn groomed(&mut self, n: u64, name: &str, said: Result<HookSaid, String>) {
        let Some(g) = self.grooms.iter_mut().find(|g| g.n == n) else {
            return;
        };
        g.runs.retain(|r| r != name);
        g.said.push((name.into(), said.clone()));
        let session = g.session;
        if let Some(s) = self.sessions.iter_mut().find(|s| Some(s.id) == session) {
            s.hears(name, Point::Groom, said);
        }
    }

    /// The tasks `ids` were played, and the session `session` has them: the look at them is its own now.
    fn take_groom(&mut self, ids: &[u64], session: u64) {
        let tasks = self.marks(ids);
        let mut free = self.grooms.iter_mut().rev();
        let g = free.find(|g| g.session.is_none() && g.tasks == tasks);
        let s = self.sessions.iter_mut().find(|s| s.id == session);
        let (Some(g), Some(s)) = (g, s) else {
            return;
        };
        g.session = Some(session);
        for (name, said) in g.said.clone() {
            s.hears(&name, Point::Groom, said);
        }
    }

    /// The guesses of a look; a tag or a task that does not exist is no guess.
    fn guesses(&self, g: &Groom) -> Vec<Guess> {
        let Some(Ok(said)) = g.answer() else {
            return Vec::new();
        };
        let ids = g.ids();
        let root = ids.first().and_then(|id| self.owner(*id));
        let project = || {
            self.sources
                .iter()
                .filter(|s| Some(s.root.as_path()) == root)
        };
        let tag = |t: &str| {
            let has = |s: &Source| s.doc.tasks.iter().any(|x| x.tags.iter().any(|x| x == t));
            project().any(|s| s.tags.contains_key(t) || has(s))
        };
        Guess::read(&said.text, &ids, tag, |id| self.known(id))
    }

    /// `tf plan guess`: a line for each task of the session `session` that has a guess; nothing when there is
    /// none.
    fn guess_text(&self, session: u64) -> String {
        let title = |id: u64| {
            self.task(id)
                .map_or(String::new(), |t| bare_title(&t.title).into())
        };
        let mine = self.grooms.iter().filter(|g| g.session == Some(session));
        let all = mine.flat_map(|g| self.guesses(g));
        all.map(|g| format!("{}\t{}\n", g.id, g.line(title)))
            .collect()
    }

    /// The looks no session has yet, for the page: the tasks, and the recommendation and the guess, why
    /// there is none, or that it is looked for.
    fn grooms_json(&self) -> serde_json::Value {
        let title = |id: u64| {
            self.task(id)
                .map_or(String::new(), |t| bare_title(&t.title).into())
        };
        let free = self.grooms.iter().filter(|g| g.session.is_none());
        let free = free.filter(|g| self.marks(&g.ids()) == g.tasks);
        let one = |g: &Groom| {
            let ids = g.ids();
            let v = match g.answer() {
                None => {
                    let looks = g.runs.iter().any(|r| r == groom::MODELS);
                    serde_json::json!({"ids": ids, "looks": looks})
                }
                Some(Err(why)) => serde_json::json!({"ids": ids, "failed": why}),
                Some(Ok(said)) => {
                    let guess: Vec<String> =
                        self.guesses(g).iter().map(|x| x.line(title)).collect();
                    match Advice::read(&said.text) {
                        Some(a) => {
                            serde_json::json!({"ids": ids, "advice": a.json(), "guess": guess})
                        }
                        None => {
                            serde_json::json!({"ids": ids, "failed": groom::NO_ADVICE, "guess": guess})
                        }
                    }
                }
            };
            v
        };
        free.map(one).collect()
    }

    /// The session `old` is the one of `session` now: its hooks go on with it.
    fn moves(&mut self, old: u64, session: u64) {
        for g in self.grooms.iter_mut().filter(|g| g.session == Some(old)) {
            g.session = Some(session);
        }
        if let Some(p) = self.progress.remove(&old) {
            self.progress.insert(session, p);
        }
        for c in self.calls.iter_mut().filter(|c| c.session == old) {
            c.session = session;
        }
        for d in self.drafts.iter_mut().filter(|d| d.session == old) {
            d.session = session;
        }
    }

    /// How many sessions work in Claude Code now, an answer to the owner included: a logout may make them fail.
    pub(crate) fn in_claude(&self) -> usize {
        let runs = |s: &&Session| s.ended.is_none() && s.claude.is_some() || s.talk.answers();
        self.sessions.iter().filter(runs).count()
    }

    /// The projects where an agent works that a restart of the server would hurt: it plans, and its
    /// plan is in memory only, or the server started it and would not see its end.
    pub(crate) fn busy(&self) -> Vec<String> {
        let plans = |s: &Session| {
            let mut of = self.planners.iter();
            of.any(|p| Some(&p.claude) == s.claude.as_ref() && p.mode != Mode::Implementing)
        };
        let runs = |s: &Session| {
            let mut of = self.runs.iter();
            of.any(|r| Some(r.n) == s.run && r.state.runs())
        };
        let on = self.sessions.iter().filter(|s| s.ended.is_none());
        let on = on.filter(|s| plans(s) || runs(s));
        // the answer comes from an agent of the server
        let on = on.chain(self.sessions.iter().filter(|s| s.talk.answers()));
        let names: BTreeSet<String> = on
            .map(|s| index::label(&s.root, self.home.as_deref()))
            .collect();
        names.into_iter().collect()
    }

    /// What still works, a line for each running session and one for the queued plans: what the owner should know
    /// before the server stops. Empty when nothing does.
    fn work(&self) -> String {
        let home = self.home.as_deref();
        let on = self.sessions.iter();
        let on = on.filter(|s| s.ended.is_none() || s.talk.answers());
        let mut out = String::new();
        for s in on {
            let title = match s.title.as_str() {
                "" => format!("session {}", s.id),
                title => title.to_string(),
            };
            out.push_str(&format!("* {title} ({})\n", index::label(&s.root, home)));
        }
        match self.sessions.iter().filter(|s| s.queued.is_some()).count() {
            0 => {}
            1 => out.push_str("* 1 plan in a queue\n"),
            n => out.push_str(&format!("* {n} plans in a queue\n")),
        }
        out
    }

    /// The home folder of the `.tf` that holds the task: the first source that has the id.
    fn owner(&self, id: u64) -> Option<&Path> {
        self.sources
            .iter()
            .find(|s| s.doc.tasks.iter().any(|t| t.id == Some(id)))
            .map(|s| s.root.as_path())
    }

    fn known(&self, id: u64) -> bool {
        self.owner(id).is_some()
    }

    /// Whether the task `id` is a draft on the disk.
    fn is_draft(&self, id: u64) -> bool {
        let mut docs = self.sources.iter().map(|s| &s.doc);
        let task = docs.find_map(|d| d.find(id).map(|i| &d.tasks[i]));
        task.is_some_and(|t| t.pic == Some(Pic::Draft))
    }

    /// Whether a session runs in the home folder `root`; a grooming has no agent and is none.
    fn runs_in(&self, root: &Path) -> bool {
        let mut all = self.sessions.iter().filter(|s| s.groomings.is_empty());
        all.any(|s| s.ended.is_none() && s.root == root && !s.bare)
    }

    /// Registers a session over `ids` (unknown ids are skipped); they are its tasks, in that order.
    /// `root` is the home folder the agent works in; without it, the one of its first task. `run` is the
    /// agent the server started, when it is that agent that speaks: its session replaces the one
    /// the server registered for it at the start, whatever its tasks.
    #[cfg(test)]
    fn start(&mut self, ids: &[u64], root: Option<&Path>, run: Option<u64>) -> Result<u64, No> {
        self.begin(ids, root, run, None)
    }

    /// `start`, with the Claude Code session the agent says it runs in (`Tf-Claude`), or the one
    /// the server named for the agent it started.
    ///
    /// The agent goes on in the session it runs in when that shares a task with these, and in the one its
    /// conversation had these tasks in before. Any other agent gets a new session, and a task that another one
    /// works is refused (`may_take`), as is one that is not of the session (`may_join`): nothing changes then.
    fn begin(
        &mut self,
        ids: &[u64],
        root: Option<&Path>,
        run: Option<u64>,
        claude: Option<&str>,
    ) -> Result<u64, No> {
        let mut tasks: Vec<u64> = Vec::new();
        for &id in ids.iter().filter(|&&id| self.known(id)) {
            if !tasks.contains(&id) {
                tasks.push(id);
            }
        }
        let first = *tasks.first().ok_or("no known task in the list")?;
        let run = run.filter(|n| self.runs.iter().any(|r| r.n == *n));
        // an agent has one running session: it goes on in it when it shares a task with these, else that
        // one is over
        let same = |x: &Session| claude.is_some() && x.claude.as_deref() == claude;
        let is_own =
            |x: &Session| x.ended.is_none() && (same(x) || (run.is_some() && x.run == run));
        let real = self.sessions.iter().filter(|x| !x.bare);
        let own: Vec<&Session> = real.filter(|x| is_own(x)).collect();
        let shares = |x: &&&Session| tasks.iter().any(|t| x.has(*t));
        let here = own.iter().find(shares).map(|x| x.id);
        // one that does not say its conversation is known by its tasks only, on either side
        let nameless = |x: &&Session| {
            x.ended.is_none() && x.groomings.is_empty() && (claude.is_none() || x.claude.is_none())
        };
        let by_task = || tasks.iter().find_map(|t| self.holder(*t).filter(nameless));
        let here = here.or_else(|| Some(by_task()?.id));
        let over: Vec<u64> = own.iter().map(|x| x.id).collect();
        // the session its Claude Code had while it planned is this one
        let bare = |x: &&Session| x.bare && x.ended.is_none();
        let mut bare = self.sessions.iter().filter(bare);
        let bare = bare.find(|x| same(x)).map(|x| x.id);
        let had = |id: &u64| self.holder(*id).filter(|x| x.ended.is_some() && same(x));
        let session = here.or_else(|| Some(tasks.iter().find_map(had)?.id));
        let mut mine = over.clone();
        mine.extend(session.iter().chain(&bare));
        for id in &tasks {
            self.may_take(*id, &mine)?;
            self.may_join(session, *id, bare)?;
        }
        for old in over.into_iter().filter(|x| Some(*x) != session) {
            let _ = self.end(old);
        }
        self.take_from(&tasks, &mine);
        let session = match session {
            Some(session) => {
                match self.running(session).is_ok() {
                    true => self.joins(session, &tasks, run, claude),
                    false => self.reopen(session, &tasks, run, claude),
                }
                session
            }
            None => {
                let root = root.or(self.owner(first)).unwrap_or(Path::new(""));
                let root = root.to_path_buf();
                let at = self.sessions.iter().position(|x| Some(x.id) == bare);
                let mut new = match at {
                    // where it planned, it goes on
                    Some(at) => self.sessions.remove(at),
                    None => Session {
                        id: self.next_id(),
                        ..Session::default()
                    },
                };
                for id in &tasks {
                    if !new.has(*id) {
                        new.tasks.push((*id, Status::Pending));
                    }
                }
                new.tasks.sort_by_key(|t| {
                    tasks
                        .iter()
                        .position(|id| *id == t.0)
                        .unwrap_or(tasks.len())
                });
                (new.bare, new.root, new.at, new.run) = (false, root, now(), run);
                new.claude = claude.map(String::from).or(new.claude);
                // the saved plan of these tasks goes along, for an agent that implements it
                let plans = |r: &Run| Some(r.n) == run && r.state == RunState::Planning;
                let mut asks = self.planners.iter();
                let asks = asks.any(|p| Some(&*p.claude) == claude && p.mode != Mode::Implementing);
                let old = attached(first, &self.sessions).filter(|x| x.is_planned() && !asks);
                let old =
                    old.filter(|x| !self.runs.iter().any(plans) && self.outdated(x).is_empty());
                if let Some(x) = old {
                    if new.saved.is_none() {
                        new.saved = x.saved.clone();
                    }
                    if new.steps.is_empty() {
                        new.steps = x.steps.clone();
                    }
                    if new.title.is_empty() {
                        (new.title, new.summary) = (x.title.clone(), x.summary.clone());
                    }
                    new.left = x.left.clone();
                }
                let id = new.id;
                self.sessions.push(new);
                id
            }
        };
        if let Some(bare) = bare.filter(|b| *b != session) {
            self.absorb(bare, session);
        }
        self.count_logs();
        let s = self.sessions.iter().find(|s| s.id == session);
        if let Some(root) = s.map(|s| s.root.clone()) {
            self.unpick(&root);
        }
        self.groom_drafts(session);
        Ok(session)
    }

    /// The session that has the task `id` now: a running one, or one that ended and goes on with it, for
    /// the task is open.
    fn holder(&self, id: u64) -> Option<&Session> {
        let open = |t: &Task| t.is_open() && t.kind != Kind::Job;
        let open = self.task(id).is_some_and(open);
        attached(id, &self.sessions).filter(|s| s.ended.is_none() || open)
    }

    /// Whether a session may take the task `id`: no other one (`mine` are the ones of the same agent) works it or
    /// has a grooming of it that waits. One rule for every way a task gets a session; the ways of the
    /// page ask it as `NoPlay`, which says the same of the button.
    fn may_take(&self, id: u64, mine: &[u64]) -> Result<(), No> {
        let has = attached(id, &self.sessions).filter(|x| x.ended.is_none());
        let Some(x) = has.filter(|x| !mine.contains(&x.id)) else {
            return Ok(());
        };
        // a result that waits is not thrown away; a grooming that failed has none
        if x.groomings.iter().any(|g| g.state != GroomState::Failed) {
            return Err(No::Refused(NoPlay::Grooms(x.id).text()));
        }
        if x.groomings.is_empty() && works(x, &self.runs) {
            return Err(No::Refused(format!(
                "the running session {} of another agent has the task {id} (`tf session end {}` in a terminal when that agent is gone)",
                x.id, x.id
            )));
        }
        Ok(())
    }

    /// The running sessions that have one of the tasks are over, but for the ones of `mine`: nobody works in them
    /// (`may_take`). What each was is looked at once more, for that says who has a task (`Session::changed`).
    fn take_from(&mut self, ids: &[u64], mine: &[u64]) {
        let has = |s: &&Session| {
            s.ended.is_none() && !mine.contains(&s.id) && ids.iter().any(|t| s.has(*t))
        };
        let gone: Vec<u64> = self.sessions.iter().filter(has).map(|s| s.id).collect();
        for id in &gone {
            let _ = self.give_up(*id);
        }
        if !gone.is_empty() {
            self.track(now());
        }
    }

    /// Whether the task `id` may be worked in the session `session` (None: a new one): it is a task of it, or an
    /// open task its tasks are blocked by. The tasks its plan wrote are its own already (`plan_committed`).
    /// `bare` is the session where the same agent planned and that it did not start.
    fn may_join(&self, session: Option<u64>, id: u64, bare: Option<u64>) -> Result<(), No> {
        let s = session.and_then(|g| self.sessions.iter().find(|s| s.id == g));
        let Some(s) = s.filter(|s| !s.has(id)) else {
            return Ok(());
        };
        let of_plan = self.sessions.iter().find(|x| Some(x.id) == bare);
        if of_plan.is_some_and(|x| x.has(id)) || self.blocks(s, id) {
            return Ok(());
        }
        Err(No::Refused(format!(
            "the task {id} is not of the session {}: its plan did not write it, and it blocks none of its tasks; a session of its own works it",
            s.id
        )))
    }

    /// Whether an open task of the session is blocked by the open task `id`, directly or through others.
    fn blocks(&self, s: &Session, id: u64) -> bool {
        let tasks = self.sources.iter().flat_map(|s| &s.doc.tasks);
        let joined = Document {
            tasks: tasks.cloned().collect(),
            ..Document::default()
        };
        let g = Graph::new(&joined);
        let mut open = s.tasks.iter().map(|t| t.0).filter(|t| g.is_open(*t));
        g.is_open(id) && open.any(|t| g.cone(t, Dir::BlockedBy, |t| g.is_open(t)).0.contains(&id))
    }

    /// The running session `session` has the tasks `ids`, in the order of the plan, after the ones that are done.
    fn joins(&mut self, session: u64, ids: &[u64], run: Option<u64>, claude: Option<&str>) {
        let Some(s) = self.sessions.iter_mut().find(|s| s.id == session) else {
            return;
        };
        let old = std::mem::take(&mut s.tasks);
        let was = |id: u64| old.iter().find(|t| t.0 == id).map(|t| t.1);
        let named = ids
            .iter()
            .map(|id| (*id, was(*id).unwrap_or(Status::Pending)));
        let named: Vec<(u64, Status)> = named.collect();
        let rest = old.iter().filter(|t| !ids.contains(&t.0)).copied();
        let (done, open): (Vec<_>, Vec<_>) = rest.partition(|t| t.1 == Status::Done);
        s.tasks = [done, named, open].concat();
        s.claude = claude.map(String::from).or(s.claude.take());
        (s.at, s.run, s.finalizing) = (now(), run.or(s.run), false);
    }

    /// The session `old`, which its agent did not start, is a part of the session `session` now: its plan, its tasks and what
    /// its hooks said.
    fn absorb(&mut self, old: u64, session: u64) {
        let Some(at) = self.sessions.iter().position(|s| s.id == old) else {
            return;
        };
        let told = self.sessions.remove(at);
        self.moves(old, session);
        if self.plans.iter().any(|(g, _)| *g == old) {
            self.plans.retain(|(g, _)| *g != session);
        }
        for (g, _) in self.plans.iter_mut().filter(|(g, _)| *g == old) {
            *g = session;
        }
        let Some(s) = self.sessions.iter_mut().find(|s| s.id == session) else {
            return;
        };
        for t in told.tasks {
            if !s.has(t.0) {
                s.tasks.push(t);
            }
        }
        if s.title.is_empty() {
            (s.title, s.summary) = (told.title, told.summary);
        }
        s.hooks
            .retain(|h| !told.hooks.iter().any(|t| t.name == h.name));
        s.hooks.extend(told.hooks);
        s.service = store::sum(s.service.iter().chain(&told.service));
        if !told.steps.is_empty() {
            s.steps = told.steps;
        }
        s.saved = told.saved.or(s.saved.take());
        for r in told.stays {
            match s
                .stays
                .iter_mut()
                .find(|x| (x.stage, x.task) == (r.stage, r.task))
            {
                Some(x) => {
                    *x = Stay {
                        done: x.done || r.done,
                        secs: x.secs + r.secs,
                        ..r
                    }
                }
                None => s.stays.push(r),
            }
        }
    }

    /// The session with the id `session`, for a request of the cli: a running one, or a saved plan that waits for its
    /// start. One that another agent works now is refused: what an older agent says comes too late. A terminal with no
    /// Claude Code speaks for the owner.
    fn meant(&self, session: u64, claude: Option<&str>) -> Result<u64, No> {
        let s = self.running(session).ok();
        let other =
            |s: &Session| claude.is_some() && s.claude.is_some() && s.claude.as_deref() != claude;
        match s.is_some_and(other) {
            true => Err(No::Refused(format!(
                "the session {session} is of another agent now: nothing was changed"
            ))),
            false => Ok(session),
        }
    }

    /// Whether an agent in the background may go on with the conversation of the session `s`, or why not.
    fn takes(&self, s: &Session) -> Result<(), String> {
        let claude = s.claude.as_ref();
        let claude = claude.ok_or("its Claude Code session is not known")?;
        let other = |x: &&Session| x.id != s.id && x.ended.is_none() && x.claude == s.claude;
        if let Some(x) = self.sessions.iter().find(other) {
            let name = match (x.bare, x.title.is_empty()) {
                (true, _) => "that has no task yet".to_string(),
                (_, true) => x.id.to_string(),
                _ => x.title.clone(),
            };
            return Err(format!("its conversation works the session {name}"));
        }
        let run = self.runs.iter().find(|r| Some(r.n) == s.run);
        if run.is_some_and(|r| r.state.runs()) {
            return Err("its agent works now".into());
        }
        if s.talk.answers() {
            return Err("its agent answers you now".into());
        }
        let left = |r: &Run| r.state != RunState::Resumed && r.note != IN_TERMINAL;
        if s.ended.is_none() && !run.is_some_and(left) {
            return Err("it runs in a terminal".into());
        }
        if !self.transcripts.contains(claude) {
            return Err("its conversation is not on this machine".into());
        }
        Ok(())
    }

    /// Whether the owner may send a message to the session, which ended: its conversation may go on, and no later
    /// session was in it.
    fn talks(&self, s: &Session) -> Result<(), String> {
        let claude = s.claude.as_deref().unwrap_or_default();
        let last = self.last_of(claude).filter(|x| x.id != s.id);
        if let Some(x) = last.filter(|x| x.ended.is_some()) {
            return Err(format!("its conversation went on in the session {}", x.id));
        }
        self.takes(s)
    }

    /// The owner says something in the conversation `claude` with no session that runs: when one ended there, it is
    /// said in that one.
    fn talked(&mut self, claude: &str) {
        let last = self.last_of(claude).filter(|s| s.ended.is_some());
        let last = last.map(|s| s.id);
        if let Some(s) = self.sessions.iter_mut().find(|s| Some(s.id) == last) {
            // the clock of Claude Code may have written the words a moment before its hook ran
            s.talked = Some(now() - 2);
        }
    }

    /// The tasks an agent wrote in the conversation `claude` while the owner talked to it after the end of its
    /// session: they are attached to that session, which stays ended. Returns its id, None when they are of none.
    fn attach(&mut self, claude: &str, ids: &[u64]) -> Option<u64> {
        if self.session_of(claude).is_some() {
            return None;
        }
        self.refresh();
        let s = self.last_of(claude)?;
        let (id, free) = (s.id, s.free);
        if s.bare || !s.groomings.is_empty() {
            return None;
        }
        let open = |id: u64| {
            let task = self.task(id);
            task.is_some_and(|t| t.group() == 0 && t.kind != Kind::Job)
        };
        let new = ids.iter().copied();
        let new = new.filter(|t| open(*t) && attached(*t, &self.sessions).is_none());
        let new: Vec<(u64, Status)> = new.map(|t| (t, Status::Pending)).collect();
        if new.is_empty() {
            return None;
        }
        // the owner let its open tasks go: they do not come back with the new ones
        let had = s.tasks.iter().filter(|t| !free || !open(t.0)).copied();
        let tasks: Vec<(u64, Status)> = had.chain(new).collect();
        let s = self.sessions.iter_mut().find(|s| s.id == id)?;
        (s.tasks, s.free) = (tasks, false);
        Some(id)
    }

    /// The agent of the session `session`, which ended, answers the message `words` of the owner in its conversation, and may do
    /// all it may in a terminal. The session stays ended.
    fn talk(&mut self, shared: &Arc<Shared>, session: u64, words: &str) -> Result<(), String> {
        let s = self.sessions.iter().find(|s| s.id == session);
        let s = s
            .filter(|s| s.ended.is_some())
            .ok_or("the session did not end")?;
        self.talks(s)?;
        let claude = s.claude.clone().unwrap_or_default();
        let run = self.runs.iter().find(|r| Some(r.n) == s.run);
        let model = run.and_then(|r| models::find(&r.model));
        let (folder, dirs) = self.place_of(&claude, &s.root);
        let line = claude::talk_line(model.unwrap_or(models::DEFAULT), &claude, &dirs);
        let log = self.starter.logs.join(format!("talk-{claude}.log"));
        let env = [("TF_TALK", "1".to_string())];
        let child = self.spawn(&line, &folder, &log, Stdio::piped(), &env);
        let child =
            child.map_err(|e| format!("cannot start `claude` in {}: {e}", folder.display()))?;
        if let Some(s) = self.sessions.iter_mut().find(|s| s.id == session) {
            s.talk = Talk::Answers;
        }
        self.talked(&claude);
        self.count_logs();
        let (shared, words) = (Arc::clone(shared), words.to_string());
        thread::spawn(move || listen(&shared, child, session, &words, &log));
        Ok(())
    }

    /// The session `session` runs again with its open tasks, the ones of `ids` first: one that ended, or one whose agent
    /// has. `run` is the agent the server started for it, `claude` the conversation it is in now.
    fn reopen(&mut self, session: u64, ids: &[u64], run: Option<u64>, claude: Option<&str>) {
        let Some(at) = self.sessions.iter().position(|s| s.id == session) else {
            return;
        };
        let place = self.span(&self.sessions[at]);
        let mut s = self.sessions.remove(at);
        // a second back: the first message of this run may come in the same one
        let before = now() - 1;
        // what was said after its end is of this part
        let ended = s.ended.filter(|_| s.talked.is_none()).unwrap_or(before);
        // a session that only groomed was in no conversation
        if let Some(old) = s.claude.take() {
            let place = place.map_or(0..store::END, |(_, span)| span);
            let same = claude == Some(old.as_str());
            s.parts.push(Part {
                claude: old,
                first: place.start,
                last: place.end,
                ended,
                again: if same { ended } else { before.max(ended) },
                done: s.done(),
            });
        }
        // what was begun begins again
        let open = s.tasks.iter_mut().filter(|t| t.1 != Status::Done);
        open.for_each(|t| t.1 = Status::Pending);
        (s.ended, s.run, s.free) = (None, None, false);
        s.left.clear();
        (s.talked, s.talk) = (None, Talk::No);
        s.queued = None;
        self.sessions.push(s);
        self.plans.retain(|(g, _)| *g != session);
        self.progress.remove(&session);
        self.joins(session, ids, run, claude);
    }

    /// A request of the agent `run` of the server (the header `Tf-Run`). One that comes after its
    /// process ended comes from the session the owner resumed in a terminal
    /// (`tf resume` gives it the number): the agent is resumed. True when it changed.
    fn heard(&mut self, run: u64) -> bool {
        let over =
            |r: &&mut Run| r.n == run && matches!(r.state, RunState::Done | RunState::Stopped);
        match self.runs.iter_mut().find(over) {
            Some(r) => {
                (r.state, r.note) = (RunState::Resumed, String::new());
                true
            }
            None => false,
        }
    }

    /// Forgets the picks of the tasks of the home folder `root`.
    fn unpick(&mut self, root: &Path) {
        let keep: Vec<u64> = self
            .picked
            .iter()
            .copied()
            .filter(|&id| self.owner(id) != Some(root))
            .collect();
        self.picked = keep;
    }

    /// `<task> <status>` sets the status of a task of the session, `add <task>` adds a task to it.
    fn update(&mut self, session: u64, body: &str) -> Result<(), No> {
        let w: Vec<&str> = body.split_whitespace().collect();
        if let ["add", id] = w.as_slice() {
            let id: u64 = id.parse().map_err(|_| "bad task id")?;
            self.running(session)?;
            if !self.known(id) {
                return Err("unknown task".into());
            }
            self.may_take(id, &[session])?;
            self.may_join(Some(session), id, None)?;
            self.take_from(&[id], &[session]);
        }
        let s = self
            .sessions
            .iter_mut()
            .find(|s| s.id == session && s.ended.is_none())
            .ok_or("no such session")?;
        match w.as_slice() {
            ["add", id] => {
                let id: u64 = id.parse().map_err(|_| "bad task id")?;
                if !s.tasks.iter().any(|(t, _)| *t == id) {
                    s.tasks.push((id, Status::Pending));
                    s.finalizing = false;
                }
            }
            [id, status] => {
                let id: u64 = id.parse().map_err(|_| "bad task id")?;
                let status = Status::parse(status).ok_or("status is working, blocked or done")?;
                let t = s
                    .tasks
                    .iter_mut()
                    .find(|(t, _)| *t == id)
                    .ok_or("the task is not in the session")?;
                t.1 = status;
                s.finalizing &= status != Status::Working;
            }
            _ => return Err("body is `<task> <status>` or `add <task>`".into()),
        }
        s.at = now();
        Ok(())
    }

    /// The session is over. Its open tasks stay attached to it until a later session changes them; `free` lets
    /// them go. The results of a grooming are discarded.
    fn end(&mut self, session: u64) -> Result<(), &'static str> {
        let of = self.sessions.iter().find(|s| s.id == session);
        let grooms = of.map_or(Vec::new(), |s| s.groomings.iter().map(|g| g.id).collect());
        if !grooms.is_empty() {
            // it ends with the last of them
            return grooms
                .into_iter()
                .try_for_each(|id| self.discard(session, id));
        }
        let s = self
            .sessions
            .iter_mut()
            .find(|s| s.id == session && s.ended.is_none())
            .ok_or("no such session")?;
        let bare = s.bare;
        s.ended = Some(now());
        s.saved = None;
        s.left.clear();
        s.added.clear();
        let (root, claude) = (s.root.clone(), s.claude.clone());
        self.plans.retain(|(g, _)| *g != session);
        self.drafts.retain(|d| d.session != session);
        // a session that was only planned in leaves no history
        if bare {
            let gone = self.sessions.iter().find(|s| s.id == session).cloned();
            gone.iter().for_each(|s| self.drop_log(s));
            self.sessions.retain(|s| s.id != session);
        }
        // with no session left there is nothing to show of its Claude Code; a hook that waits is
        // told so (`settled`)
        if let Some(c) = claude.filter(|c| self.session_of(c).is_none()) {
            self.planners.retain(|p| p.claude != c);
        }
        // the picks of a project are for its sessions: gone with the last of them
        if !self.runs_in(&root) {
            self.unpick(&root);
        }
        // the oldest ended ones go out
        let waits = |s: &Session| s.is_planned() && self.block(s) == Block::Planned;
        let ended = self.sessions.iter().filter(|s| s.ended.is_some());
        let mut ended: Vec<Session> = ended.filter(|s| !waits(s)).cloned().collect();
        ended.sort_by_key(|s| s.ended);
        let many = ended.len().saturating_sub(HISTORY);
        for oldest in &ended[..many] {
            self.drop_log(oldest);
            self.sessions.retain(|s| s.id != oldest.id);
        }
        self.count_logs();
        // an agent the server started is kept while a session shows it
        let shown: HashSet<u64> = self.sessions.iter().filter_map(|s| s.run).collect();
        self.runs.retain(|r| shown.contains(&r.n));
        Ok(())
    }

    /// The running session `session`, for the plan commands.
    fn running(&self, session: u64) -> Result<&Session, &'static str> {
        self.sessions
            .iter()
            .find(|s| s.id == session && s.ended.is_none())
            .ok_or("no such session")
    }

    /// The agent does the end the owner chose in the planning now (`tf session finalize`).
    fn finalize(&mut self, session: u64) -> Result<(), No> {
        let claude = self.running(session)?.claude.clone();
        let mut planners = self.planners.iter();
        let planner = planners.find(|p| claude.as_ref() == Some(&p.claude));
        if planner.is_some_and(|p| p.mode != Mode::Implementing) {
            return Err(No::Refused(
                "the session plans: there is no work to end yet".into(),
            ));
        }
        let s = self.sessions.iter_mut().find(|s| s.id == session);
        let s = s.ok_or("no such session")?;
        (s.finalizing, s.at) = (true, now());
        Ok(())
    }

    /// One event of the plan of a running session; the only way a plan changes (`Plan::step`). Both
    /// ways to answer how the session ends pass here, the page and the terminal: with one of the
    /// options the session finalizes; words of the owner's own may ask for more work.
    fn plan_event(&mut self, session: u64, e: plan::Event) -> Result<String, &'static str> {
        self.running(session)?;
        let at = match self.plans.iter().position(|(g, _)| *g == session) {
            Some(i) => i,
            None => {
                let n = self.number();
                self.plans.push((session, Plan::new(n)));
                self.plans.len() - 1
            }
        };
        let ends = match &e {
            plan::Event::Ask(q) => q.ends().then_some(false),
            plan::Event::Answer(key, text) => {
                let mut all = self.plans[at].1.questions.iter();
                let q = all.find(|q| q.key == *key && q.ends());
                q.map(|q| q.options.iter().any(|o| o.label.trim() == text.trim()))
            }
            _ => None,
        };
        let r = self.plans[at].1.step(e);
        let s = self.sessions.iter_mut().find(|s| s.id == session);
        if let (Some(s), Some(ends), true) = (s, ends, r.is_ok()) {
            s.finalizing = ends;
        }
        if self.plans[at].1.is_empty() {
            self.plans.remove(at);
        }
        r
    }

    fn number(&mut self) -> u64 {
        self.numbers += 1;
        self.numbers
    }

    /// The running session the Claude Code session `claude` works in, the last one it started.
    fn session_of(&self, claude: &str) -> Option<u64> {
        let mut all = self.sessions.iter().rev();
        all.find(|s| s.ended.is_none() && s.claude.as_deref() == Some(claude))
            .map(|s| s.id)
    }

    fn planner(&mut self, claude: &str) -> Option<&mut Planner> {
        self.planners.iter_mut().find(|p| p.claude == claude)
    }

    /// The Claude Code session `claude` plans in the home folder `root`: its session shows it, a
    /// new bare one when it has none. Returns the id of the session.
    fn plans_now(&mut self, claude: &str, root: &Path) -> u64 {
        match self.planner(claude) {
            Some(p) => {
                p.mode = Mode::Planning;
                p.text.clear();
            }
            None => self.planners.push(Planner {
                claude: claude.into(),
                mode: Mode::Planning,
                text: String::new(),
                waits: Vec::new(),
                changed: Vec::new(),
            }),
        }
        if let Some(id) = self.session_of(claude) {
            let s = self.sessions.iter_mut().find(|s| s.id == id);
            if let Some(s) = s {
                s.finalizing = false;
                // the saved plan it came with is planned again
                if s.saved.take().is_some() {
                    s.steps.clear();
                }
            }
            return id;
        }
        let id = self.next_id();
        self.sessions.push(Session {
            id,
            bare: true,
            root: root.to_path_buf(),
            at: now(),
            claude: Some(claude.into()),
            ..Session::default()
        });
        id
    }

    /// The agent the server started that runs as the Claude Code session `claude` is `state` now;
    /// nothing for any other session, and for an agent whose process ended.
    fn run_is(&mut self, claude: &str, state: RunState) {
        let of = self.session_of(claude);
        let run = self.sessions.iter().find(|s| Some(s.id) == of);
        let run = run.and_then(|s| s.run);
        let mut runs = self.runs.iter_mut();
        if let Some(r) = runs.find(|r| Some(r.n) == run && r.state.runs()) {
            r.state = state;
        }
    }

    /// What a hook of the Claude Code session `claude` says. Some: the hook waits, under this
    /// number, for the owner (`settled`).
    fn hooked(&mut self, claude: &str, root: &Path, event: Event) -> Option<u64> {
        let session = self.session_of(claude);
        if let Some(s) = self.sessions.iter_mut().find(|s| Some(s.id) == session) {
            s.at = now();
        }
        if session.is_none() && matches!(event, Event::Prompt { .. }) {
            self.talked(claude);
            self.count_logs();
        }
        match event {
            Event::Enter => {
                self.plans_now(claude, root);
            }
            Event::Prompt { plan } => {
                // a tool call that asked is over when the owner writes a prompt
                let of = self.plans.iter_mut().find(|(g, _)| Some(*g) == session);
                if let Some((_, p)) = of {
                    p.withdraw(None);
                }
                if plan {
                    self.plans_now(claude, root);
                    return None;
                }
                let holds = |id: u64| {
                    let mut plans = self.plans.iter();
                    !self.is_bare(id) || plans.any(|(g, p)| *g == id && !p.is_empty())
                };
                match session {
                    // plan mode was left with nothing proposed: it was no work of tf
                    Some(id) if !holds(id) => {
                        let _ = self.end(id);
                    }
                    _ => self.approved(claude),
                }
            }
            Event::Ask { plan, questions } => {
                // the host of a background agent cannot say the mode: the ui knows it
                let planned = plan
                    || self
                        .planner(claude)
                        .is_some_and(|p| p.mode != Mode::Implementing);
                let session = match session {
                    _ if plan => self.plans_now(claude, root),
                    Some(id) => id,
                    None => return None,
                };
                if let Some(reply) = self.tells_added(claude).filter(|_| planned) {
                    return self.sends_back(claude, reply);
                }
                if let Some(reply) = self.changes(claude).filter(|_| planned) {
                    return self.sends_back(claude, reply);
                }
                if planned && !questions.iter().all(|q| self.has_cause(session, q)) {
                    return self.sends_back(claude, Reply::NoCause);
                }
                let mut asked = Vec::new();
                for q in questions {
                    let q = plan::Question { planned, ..q };
                    let key = self.plan_event(session, plan::Event::Ask(q)).ok()?;
                    let of = self.plans.iter().find(|(g, _)| *g == session)?;
                    asked.push((key.clone(), of.1.card(&key)));
                }
                return self.waits(claude, Asked::Questions(asked));
            }
            Event::Exit { text } => {
                self.plans_now(claude, root);
                if let Some(reply) = self.tells_added(claude).or_else(|| self.changes(claude)) {
                    return self.sends_back(claude, reply);
                }
                if self.session_of(claude).is_some_and(|s| !self.has_end(s)) {
                    return self.sends_back(claude, Reply::NoEnd);
                }
                let p = self.planner(claude)?;
                (p.mode, p.text) = (Mode::Ready, text);
                self.run_is(claude, RunState::Ready);
                return self.waits(claude, Asked::Plan);
            }
            Event::Answered(said) => {
                for (text, answer) in said {
                    let mut plans = self.plans.iter();
                    let of = plans.find(|(g, _)| Some(*g) == session)?;
                    let open = |q: &&plan::Question| q.text == text && q.answer.is_none();
                    if let Some(q) = of.1.questions.iter().find(open) {
                        let e = plan::Event::Answer(q.key.clone(), answer);
                        let _ = self.plan_event(session?, e);
                    }
                }
            }
            // `start implementation` was said on the page for the plan that waited last: `Exit`
            // makes a new plan wait again
            Event::Permit => {
                let p = self.planner(claude)?;
                if p.mode == Mode::Implementing {
                    return self.sends_back(claude, Reply::Start);
                }
            }
            Event::Approved => self.approved(claude),
            // the owner dropped the plan: the agent cannot leave plan mode by itself, and with
            // nothing of the session on the page it is over. Its next word makes a new one
            Event::Rest => {
                let has_plan = |id| self.plans.iter().any(|(g, p)| *g == id && !p.is_empty());
                if let Some(id) = session.filter(|id| self.is_bare(*id) && !has_plan(*id)) {
                    let _ = self.end(id);
                }
            }
            Event::Over => match session {
                Some(id) if self.is_bare(id) => {
                    let _ = self.end(id);
                }
                _ => self.planners.retain(|p| p.claude != claude),
            },
        }
        None
    }

    /// Whether an agent only plans in the session `id` (`Session::bare`).
    fn is_bare(&self, id: u64) -> bool {
        self.sessions.iter().any(|s| s.id == id && s.bare)
    }

    /// Whether the session is about work of tf: an agent started it, or it or its plan has a task.
    fn is_work(&self, session: u64) -> bool {
        let mut plans = self.plans.iter();
        let bare = |s: &Session| s.id == session && s.bare && s.tasks.is_empty();
        !self.sessions.iter().any(bare)
            || plans.any(|(g, p)| *g == session && !(p.proposals.is_empty() && p.drafts.is_empty()))
    }

    /// Whether the plan of the session asked how it ends, so that the implementation does not have to. In a
    /// session with no work of tf there is nothing to ask.
    fn has_end(&self, session: u64) -> bool {
        let mut plans = self.plans.iter();
        let asks = |q: &plan::Question| q.planned && q.asks_end();
        !self.is_work(session) || plans.any(|(g, p)| *g == session && p.questions.iter().any(asks))
    }

    /// Whether the question of the plan of the session names the tasks it came from (`^<id>`), all of
    /// them there. In a session with no work of tf, and for the end of a session, there is nothing to name.
    fn has_cause(&self, session: u64, q: &plan::Question) -> bool {
        let plan = self.plans.iter().find(|(g, _)| *g == session);
        let plan = plan.map(|(_, p)| p);
        if q.asks_end() || !self.is_work(session) {
            return true;
        }
        let known = |name: &String| match name.parse() {
            Ok(id) => self.known(id),
            Err(_) => plan.is_some_and(|p| p.links_to(name)),
        };
        let causes = plan::causes(&q.text);
        !causes.is_empty() && causes.iter().all(known)
    }

    /// The plan of the Claude Code session was approved, or it left plan mode.
    fn approved(&mut self, claude: &str) {
        if let Some(session) = self.session_of(claude) {
            self.takes_steps(claude, session, &[]);
            let s = self.sessions.iter_mut().find(|s| s.id == session);
            s.into_iter().for_each(|s| s.added.clear());
        }
        if let Some(p) = self.planner(claude) {
            p.mode = Mode::Implementing;
            p.changed.clear();
        }
    }

    /// A hook that gets this reply at once: the owner does not see what it asks.
    fn sends_back(&mut self, claude: &str, reply: Reply) -> Option<u64> {
        let n = self.waits(claude, Asked::Questions(Vec::new()))?;
        let mut waits = self.planner(claude)?.waits.iter_mut();
        waits.find(|w| w.0 == n)?.2 = Some(reply);
        Some(n)
    }

    /// The tasks the owner added that the model does not know yet, as the reply that names them; it knows them then.
    fn tells_added(&mut self, claude: &str) -> Option<Reply> {
        let session = self.session_of(claude);
        let s = self.sessions.iter_mut().find(|s| Some(s.id) == session)?;
        let ids = std::mem::take(&mut s.added);
        let title = |id: u64| self.task(id).map(|t| bare_title(&t.title).to_string());
        let tasks: Vec<_> = ids
            .iter()
            .filter_map(|id| Some((*id, title(*id)?)))
            .collect();
        (!tasks.is_empty()).then_some(Reply::Added(tasks, Vec::new()))
    }

    /// What adding a task to the session does; None when it is not planned or groomed.
    fn adds(&self, s: &Session) -> Option<Adds> {
        if s.ended.is_some() {
            // one that starts when its agent has ended is as good as started
            let rests = s.is_planned() && !self.after.contains_key(&s.id);
            let rests = rests && self.block(s) == Block::Planned && !failed(s, &self.sessions);
            return rests.then_some(Adds::Now);
        }
        if !s.groomings.is_empty() {
            return Some(Adds::Groom);
        }
        if !works(s, &self.runs) {
            return None;
        }
        let mut planners = self.planners.iter();
        match planners.find(|p| s.claude.as_ref() == Some(&p.claude)) {
            Some(p) if p.awaits_approval() => Some(Adds::Now),
            Some(p) => (p.mode == Mode::Planning).then_some(Adds::Warn),
            None => {
                let run = self.runs.iter().find(|r| Some(r.n) == s.run);
                let plans = run.is_some_and(|r| r.state == RunState::Planning);
                plans.then_some(Adds::Warn)
            }
        }
    }

    /// The owner adds the tasks `ids` to what the session plans or grooms. The ones that cannot join are skipped, and
    /// named with the reason; an error, with nothing changed, when none is left. An agent that plans hears of them
    /// with its next question or plan, or at once when one of these waits; a saved plan is dropped, and an agent
    /// with `model` plans all of it, in the conversation of the session when the owner chose to go `on` in it.
    fn include(
        &mut self,
        shared: &Arc<Shared>,
        session: u64,
        ids: &[u64],
        on: bool,
        model: &'static Model,
    ) -> Result<String, String> {
        self.refresh();
        let s = self.sessions.iter().find(|s| s.id == session);
        let s = s.ok_or("no such session")?;
        let adds = self.adds(s);
        let adds = adds.ok_or("the session is not planned or groomed now: it takes no task")?;
        let why = |id: u64| -> Option<String> {
            let Some(t) = self.task(id) else {
                return Some("no file has it".into());
            };
            if s.has(id) {
                return Some("the session has it already".into());
            }
            if self.owner(id) != Some(&s.root) {
                return Some("a task of another project".into());
            }
            if adds != Adds::Groom {
                let taken = || match self.may_take(id, &[session]) {
                    Err(No::Refused(why)) => Some(why),
                    Err(No::Bad(why)) => Some(why.into()),
                    Ok(()) => None,
                };
                return self.noplay(id).map(NoPlay::text).or_else(taken);
            }
            let may = |p| groomable(p, t.kind, id, &self.sessions, &self.runs);
            match t.pic {
                Some(Pic::Todo) => Some("todo: it is groomed again with your words only".into()),
                Some(p) if may(p) => None,
                _ => Some("it cannot be groomed now".into()),
            }
        };
        let (mut new, mut said): (Vec<u64>, String) = (Vec::new(), String::new());
        for &id in ids {
            match why(id) {
                Some(why) => said.push_str(&format!("skipped {id}: {why}\n")),
                None if new.contains(&id) => {}
                None => new.push(id),
            }
        }
        if new.is_empty() {
            return Err(format!("no task to add\n{said}"));
        }
        let ended = s.ended.is_some();
        if ended && on {
            self.takes(s)?;
        }
        let (root, claude) = (s.root.clone(), s.claude.clone());
        let groomer = s.groomings.first().map(|g| g.model.clone());
        self.take_from(&new, &[session]);
        if let Some(groomer) = groomer {
            new.iter()
                .for_each(|id| self.groom_in(session, *id, &groomer, ""));
        } else if ended {
            let mut all = self.drop_saved(session)?;
            all.extend(&new);
            let into = on.then_some(session);
            let did = self.start_agent(shared, &root, &all, Work::Plan(&all), into, model);
            said.insert_str(0, &format!("{did}\n"));
        } else {
            if let Some(s) = self.sessions.iter_mut().find(|s| s.id == session) {
                s.tasks.extend(new.iter().map(|id| (*id, Status::Pending)));
                s.added.extend(&new);
                s.at = now();
            }
            self.groom_drafts(session);
            self.interrupts(session, &claude.unwrap_or_default());
        }
        self.count_logs();
        Ok(said)
    }

    /// What a hook of the planning waits for is not decided any more, for tasks were added: it gets them at once. The
    /// questions with no answer go; the answers that were given to the others go along, for the model has them not.
    fn interrupts(&mut self, session: u64, claude: &str) {
        let waits = |w: &(u64, Asked, Option<Reply>)| w.2.is_none();
        let planner = self.planner(claude);
        let Some(asked) = planner.and_then(|p| Some(p.waits.iter().find(|w| waits(w))?.1.clone()))
        else {
            return;
        };
        let Some(Reply::Added(tasks, _)) = self.tells_added(claude) else {
            return;
        };
        let Asked::Questions(keys) = asked else {
            return self.back_to_planning(claude, Reply::Added(tasks, Vec::new()));
        };
        let keys: Vec<String> = keys.into_iter().map(|(k, _)| k).collect();
        let mut given = Vec::new();
        if let Some((_, p)) = self.plans.iter_mut().find(|(g, _)| *g == session) {
            let mine = p.questions.iter().filter(|q| keys.contains(&q.key));
            given.extend(mine.filter_map(|q| Some((q.text.clone(), q.answer.clone()?))));
            p.withdraw(Some(&keys));
        }
        let open = self.planner(claude).into_iter().flat_map(|p| &mut p.waits);
        for w in open.filter(|w| waits(w)) {
            w.2 = Some(Reply::Added(tasks.clone(), given.clone()));
        }
    }

    /// The changed answers the model does not have yet, as the reply that gives them; it has them
    /// then.
    fn changes(&mut self, claude: &str) -> Option<Reply> {
        let session = self.session_of(claude);
        let changed = std::mem::take(&mut self.planner(claude)?.changed);
        let (_, plan) = self.plans.iter().find(|(g, _)| Some(*g) == session)?;
        let now = changed.iter().filter_map(|(key, _)| {
            let q = plan.questions.iter().find(|q| q.key == *key)?;
            Some((q.text.clone(), q.answer.clone()?))
        });
        let now: Vec<_> = now.collect();
        (!now.is_empty()).then_some(Reply::Changed(now))
    }

    /// The owner answers a question on the page, or answers it again. The answers of questions asked
    /// together go to the model with the last one: until then a new one only takes the place of
    /// the old. After that the model has to hear of it: a plan that waits for its approval goes back
    /// at once, for it was made with the old answer, else its next question or plan does.
    fn answered(
        &mut self,
        session: u64,
        key: String,
        text: String,
    ) -> Result<String, &'static str> {
        let of = self.plans.iter().find(|(g, _)| *g == session);
        let q = of.and_then(|(_, p)| p.questions.iter().find(|q| q.key == key));
        let old = q.and_then(|q| Some((q.answer.clone()?, q.may_change())));
        let new = text.trim().to_string();
        let answer = plan::Event::Answer(key.clone(), text);
        let Some((old, may)) = old.filter(|(old, _)| *old != new) else {
            return self.plan_event(session, answer);
        };
        if new.is_empty() {
            return Err("the new answer is empty");
        }
        // no agent has the old one: the next try of the grooming reads what stands then
        if !self.running(session)?.groomings.is_empty() {
            return self.plan_event(session, answer);
        }
        let claude = self.running(session)?.claude.clone().unwrap_or_default();
        let p = self.planner(&claude).filter(|p| may && p.takes_changes());
        let p = p.ok_or("an answer changes only until the plan is approved")?;
        let on_the_way = p.waits.iter().any(|(_, asked, _)| {
            matches!(asked, Asked::Questions(keys) if keys.iter().any(|(k, _)| *k == key))
        });
        if !on_the_way {
            match p.changed.iter().position(|(k, _)| *k == key) {
                // the model has this one: nothing changed for it
                Some(i) if p.changed[i].1 == new => drop(p.changed.remove(i)),
                Some(_) => {}
                None => p.changed.push((key, old)),
            }
        }
        let said = self.plan_event(session, answer)?;
        if self.planner(&claude).is_some_and(|p| p.awaits_approval()) {
            if let Some(reply) = self.changes(&claude) {
                self.back_to_planning(&claude, reply);
            }
        }
        Ok(said)
    }

    /// The plan that waits for its approval goes back to the model with this reply.
    fn back_to_planning(&mut self, claude: &str, reply: Reply) {
        if let Some(p) = self.planner(claude) {
            let mut waits = p.waits.iter_mut();
            if let Some(w) = waits.find(|w| w.1 == Asked::Plan && w.2.is_none()) {
                w.2 = Some(reply);
            }
            (p.mode, p.text) = (Mode::Planning, String::new());
        }
        self.run_is(claude, RunState::Planning);
    }

    /// Notes that a hook waits; a session with no planner (it asks outside plan mode) gets one.
    fn waits(&mut self, claude: &str, asked: Asked) -> Option<u64> {
        let n = self.number();
        if self.planner(claude).is_none() {
            self.planners.push(Planner {
                claude: claude.into(),
                mode: Mode::Implementing,
                text: String::new(),
                waits: Vec::new(),
                changed: Vec::new(),
            });
        }
        self.planner(claude)?.waits.push((n, asked, None));
        Some(n)
    }

    /// The answer of the owner to the hook that waits under the number `n`; None while there is
    /// none. The questions are answered when every one of them is. A wait nobody knows any more
    /// (its session ended) is over: the terminal asks.
    fn settled(&self, claude: &str, n: u64) -> Option<Reply> {
        let of = self.planners.iter().find(|p| p.claude == claude);
        let wait = of.and_then(|p| p.waits.iter().find(|w| w.0 == n));
        let Some((_, asked, reply)) = wait else {
            return Some(Reply::Terminal);
        };
        if reply.is_some() {
            return reply.clone();
        }
        let Asked::Questions(keys) = asked else {
            return None;
        };
        let session = self.session_of(claude);
        let Some((_, p)) = self.plans.iter().find(|(g, _)| Some(*g) == session) else {
            return Some(Reply::Terminal);
        };
        let said = keys.iter().map(|(key, _)| {
            let q = p.questions.iter().find(|q| q.key == *key)?;
            Some((q.text.clone(), q.answer.clone()?))
        });
        said.collect::<Option<Vec<_>>>().map(Reply::Answers)
    }

    /// The hook waits no more. With `withdrawn` the tool call is gone too (the owner stopped it in
    /// the terminal): its questions go with it.
    fn waited(&mut self, claude: &str, n: u64, withdrawn: bool) {
        let session = self.session_of(claude);
        let Some(p) = self.planner(claude) else {
            return;
        };
        let Some(at) = p.waits.iter().position(|w| w.0 == n) else {
            return;
        };
        let (_, asked, _) = p.waits.remove(at);
        if !withdrawn {
            return;
        }
        match asked {
            Asked::Plan => {
                (p.mode, p.text) = (Mode::Planning, String::new());
                self.run_is(claude, RunState::Planning);
            }
            Asked::Questions(keys) => {
                let keys: Vec<String> = keys.into_iter().map(|(k, _)| k).collect();
                if let Some((_, p)) = self.plans.iter_mut().find(|(g, _)| Some(*g) == session) {
                    p.withdraw(Some(&keys));
                }
            }
        }
    }

    /// What the owner says on the page to the hooks of a session that wait: `start`, `queue`, `save`, `keep`
    /// (with a text) for the plan, `terminal` for all of them. `start` may name a model, and the conversation
    /// (`Way`): the agent goes on when it runs with that model, and else it saves the plan, which another
    /// agent implements in the same session.
    fn replied(&mut self, session: u64, what: &str, body: &str) -> Result<(), &'static str> {
        let claude = self.running(session)?.claude.clone();
        let claude = claude.ok_or("nothing waits for an answer")?;
        if what == "start" && self.held(self.running(session)?).is_some() {
            return Err("another implementation runs that this one must not run beside");
        }
        let run = self.running(session)?.run;
        let run = self
            .runs
            .iter()
            .find(|r| Some(r.n) == run && r.state.runs());
        let (name, way) = Way::read(body);
        let begins = ["start", "queue"].contains(&what);
        let model = match begins && !name.is_empty() {
            true => Some(models::find(&name).ok_or("no such model")?),
            false => None,
        };
        let queues = what == "queue";
        if queues && queue(&self.running(session)?.root, &self.sessions).len() >= QUEUE {
            return Err(FULL);
        }
        let now = run.and_then(|r| models::find(&r.model));
        let fresh = what == "start" && way == Some(Way::Fresh);
        let model = match fresh {
            true => model.or(now).or(Some(models::DEFAULT)),
            // the plan is saved and waits, whoever implements it
            false if queues => model.or(now).or(Some(models::DEFAULT)),
            false => model.filter(|m| run.is_none_or(|r| r.model != m.id)),
        };
        let on = way == Some(Way::On);
        if model.is_some() && on && run.is_none() {
            return Err(
                "its conversation is open in a terminal: only a fresh agent takes another model",
            );
        }
        let what = if model.is_some() { "save" } else { what };
        let of = self.plans.iter().find(|(g, _)| *g == session);
        let proposes = of.is_some_and(|(_, p)| !p.standing().is_empty());
        if what == "save" && !proposes && self.running(session)?.tasks.is_empty() {
            return Err("the plan has no task to keep it for");
        }
        self.switch.remove(&claude);
        let p = self.planner(&claude).ok_or("nothing waits for an answer")?;
        let mut open = p.waits.iter_mut().filter(|w| w.2.is_none());
        if what == "terminal" {
            open.for_each(|w| w.2 = Some(Reply::Terminal));
            // an agent in the background ends now: its note tells `watch` that the owner ended it.
            // Its state stays until then, for its last words are not the ones of a resumed one
            let run = self.running(session)?.run;
            if let Some(n) = run {
                self.take_over(n);
            }
            return Ok(());
        }
        let wait = open.find(|w| w.1 == Asked::Plan);
        let wait = wait.ok_or("the plan does not wait for its approval")?;
        if what == "save" {
            wait.2 = Some(Reply::Save);
            let then = if queues { Then::Queue } else { Then::Start };
            self.switch.extend(model.map(|m| (claude, (m, on, then))));
        } else if what == "start" {
            wait.2 = Some(Reply::Start);
            p.mode = Mode::Implementing;
            self.run_is(&claude, RunState::Implementing);
        } else {
            self.back_to_planning(&claude, Reply::Keep(body.trim().to_string()));
        }
        Ok(())
    }

    /// The owner goes on in a terminal with the work of the agent `run`, whose process ends: its note
    /// tells `watch` so. False when its process does not run.
    fn take_over(&mut self, run: u64) -> bool {
        let mut runs = self.runs.iter_mut();
        let Some(r) = runs.find(|r| r.n == run && r.state.runs()) else {
            return false;
        };
        r.note = IN_TERMINAL.into();
        let mode = match r.state {
            RunState::Implementing => "auto",
            _ => "plan",
        };
        self.handed.insert(run, mode);
        true
    }

    /// The session of the Claude Code session `claude`: the running one, else the last that ended.
    fn last_of(&self, claude: &str) -> Option<&Session> {
        let of = |s: &&Session| s.claude.as_deref() == Some(claude);
        self.sessions
            .iter()
            .filter(of)
            .max_by_key(|s| s.ended.unwrap_or(u64::MAX))
    }

    /// What `tf resume` needs to open the session `claude`, once no agent of the server runs on it.
    fn handed(&self, claude: &str) -> Option<Handed> {
        let s = self.last_of(claude)?;
        let run = s.run.and_then(|n| self.runs.iter().find(|r| r.n == n));
        let mode = run.and_then(|r| match r.note.as_str() {
            IN_TERMINAL => Some(self.handed.get(&r.n).copied().unwrap_or("plan")),
            UNSEEN => Some("auto"),
            LOST => Some("plan"),
            _ => None,
        });
        Some(Handed {
            root: s.root.clone(),
            run: s.run,
            mode: mode.map(String::from),
            lost: run.is_some_and(|r| [LOST, UNSEEN].contains(&r.note.as_str())),
        })
    }

    /// The plan is approved and written: it is gone, and the tasks it wrote are told to the agents
    /// of the project (`changes`).
    /// `body` is the ids it wrote on the first line, then a line `<key> <id>` for each proposal: the plan calls them by their keys.
    fn plan_committed(&mut self, session: u64, root: Option<&Path>, body: &str) {
        let (ids, keys) = written(body);
        let home = self
            .sessions
            .iter()
            .find(|s| s.id == session)
            .map(|s| s.root.clone());
        self.plans.retain(|(g, _)| *g != session);
        // what the plan wrote is of the session: its tasks, and the questions the owner answered
        self.refresh();
        let free = |id: &u64| self.known(*id) && self.holder(*id).is_none();
        let new: Vec<u64> = ids.iter().copied().filter(free).collect();
        if let Some(s) = self.sessions.iter_mut().find(|s| s.id == session) {
            for id in new {
                if !s.tasks.iter().any(|(t, _)| *t == id) {
                    s.tasks.push((id, Status::Pending));
                }
            }
        }
        // they were planned with the others
        let s = self.sessions.iter().find(|s| s.id == session);
        let new = ids
            .iter()
            .filter(|t| s.is_some_and(|s| s.has(**t) && !self.is_closed(s, **t)));
        let new: Vec<u64> = new.copied().collect();
        if let Some(s) = self.sessions.iter_mut().find(|s| s.id == session) {
            let at = progress::row(&s.stays, Stage::Plan, ALL).map(|r| r.at);
            for id in new.into_iter().filter(|_| at.is_some()) {
                progress::enter(&mut s.stays, Stage::Plan, id, at.unwrap_or(0));
            }
        }
        let claude = self.running(session).ok().and_then(|s| s.claude.clone());
        if let Some(claude) = claude {
            self.approved(&claude);
            self.takes_steps(&claude, session, &keys);
            let plan = self.planner(&claude).map(|p| with_keys(&p.text, &keys));
            let marks = self.marks_of(session);
            let s = self.sessions.iter_mut().find(|s| s.id == session);
            if let (Some(s), Some(text)) = (s, plan.filter(|t| !t.is_empty())) {
                s.saved = Some(Saved { text, marks });
            }
        }
        if let Some(root) = root.map(Path::to_path_buf).or(home) {
            let n = self.changes.last().map_or(1, |c| c.0 + 1);
            self.changes.push((n, root, ids));
        }
    }

    /// Reads the files again, now: what was written a moment ago is not in the last poll yet. A file
    /// that cannot be read keeps what the poll has.
    fn refresh(&mut self) {
        for s in &mut self.sources {
            if let Ok(text) = std::fs::read_to_string(index::tf_md(&s.root)) {
                s.doc = Document::parse(&text);
            }
        }
    }

    fn task(&self, id: u64) -> Option<&Task> {
        let mut docs = self.sources.iter().map(|s| &s.doc);
        docs.find_map(|d| d.find(id).map(|i| &d.tasks[i]))
    }

    /// The process that held the plan of the session `session` wrote its tasks: the session ends, and
    /// its plan is kept (`Session::saved`). `body` is the ids it wrote on the first line, then a line
    /// `<key> <id>` for each proposal: the plan calls them by their keys, and who implements it later
    /// has the text only. Returns the id of the session.
    fn save_plan(
        &mut self,
        shared: &Arc<Shared>,
        session: u64,
        root: Option<&Path>,
        body: &str,
    ) -> Result<u64, &'static str> {
        let (_, keys) = written(body);
        self.refresh();
        let claude = self.running(session)?.claude.clone();
        let then = claude.as_ref().and_then(|c| self.switch.remove(c));
        let planner = claude.as_deref().and_then(|c| self.planner(c));
        let text = planner.map_or(String::new(), |p| with_keys(&p.text, &keys));
        let run = self.running(session)?.run;
        self.plan_committed(session, root, body);
        let marks = self.marks_of(session);
        if marks.is_empty() {
            return Err("the plan has no task to keep it for");
        }
        let id = session;
        if let Some(s) = self.sessions.iter_mut().find(|s| s.id == id && s.bare) {
            (s.bare, s.at) = (false, now());
            s.root = root.map_or_else(|| s.root.clone(), Path::to_path_buf);
        }
        self.end(id)?;
        if let Some(s) = self.sessions.iter_mut().find(|s| s.id == id) {
            // its agent is told to end: nobody resumes it for this plan
            s.run = None;
            s.at = now();
            // a saved plan was planned, also when nobody looked while it was made
            for id in std::iter::once(ALL).chain(marks.iter().map(|m| m.0)) {
                if progress::row(&s.stays, Stage::Plan, id).is_none() {
                    progress::enter(&mut s.stays, Stage::Plan, id, now());
                }
            }
            s.saved = Some(Saved { text, marks });
            s.tasks
                .iter_mut()
                .filter(|t| t.1 != Status::Done)
                .for_each(|t| t.1 = Status::Pending);
        }
        // it completed the planning: that is what says who has the tasks
        self.track(now());
        self.count_logs();
        // the owner started it with another agent: in the same conversation it waits for the end of this one
        match then {
            Some((model, on, Then::Queue)) => {
                if let Err(why) = self.queue_up(id, model, on) {
                    let s = self.sessions.iter_mut().find(|s| s.id == id);
                    s.into_iter().for_each(|s| s.refused = why.clone());
                }
            }
            Some((model, true, _)) if run.is_some_and(|n| self.procs.contains_key(&n)) => {
                self.after.insert(id, (run.unwrap_or(0), model));
            }
            Some((model, on, _)) => self.implement_saved(shared, id, on, model),
            None => {}
        }
        Ok(id)
    }

    /// The tasks a plan of the session is about, each as it is now (`Task::mark`): what the session still has to
    /// do; a question it asked is closed already.
    fn marks_of(&self, session: u64) -> Vec<(u64, String)> {
        let s = self.sessions.iter().find(|s| s.id == session);
        let tasks = s.map_or(&[][..], |s| &s.tasks);
        let todo = tasks.iter().filter(|t| t.1 != Status::Done);
        let mark = |t: &(u64, Status)| Some((t.0, self.task(t.0)?.mark()));
        todo.filter_map(mark).collect()
    }

    /// `implement` for a start the owner gave before the plan was saved: a refusal is shown on the card.
    fn implement_saved(
        &mut self,
        shared: &Arc<Shared>,
        session: u64,
        on: bool,
        model: &'static Model,
    ) {
        if let Err(why) = self.implement(shared, session, on, model) {
            let s = self.sessions.iter_mut().find(|s| s.id == session);
            s.into_iter().for_each(|s| s.refused = why.clone());
        }
    }

    /// The saved plan of the session `session` goes to the end of the queue of its project, or keeps its place there
    /// with another model or way.
    fn queue_up(&mut self, session: u64, model: &'static Model, on: bool) -> Result<(), String> {
        let of = |s: &&Session| s.id == session && s.is_planned();
        let s = self.sessions.iter().find(of).ok_or("no such session")?;
        if failed(s, &self.sessions) {
            return Err("its agent failed: continue or restart the session".into());
        }
        let changed = self.outdated(s);
        if !changed.is_empty() {
            return Err(too_old(&changed));
        }
        if let Some(why) = s.saved.as_ref().and_then(|p| unfit(&p.text)) {
            return Err(why);
        }
        let place = match &s.queued {
            Some(q) => q.place,
            None if queue(&s.root, &self.sessions).len() >= QUEUE => return Err(FULL.into()),
            None => {
                let all = self.sessions.iter().filter_map(|s| s.queued.as_ref());
                all.map(|q| q.place + 1).max().unwrap_or(1)
            }
        };
        if let Some(s) = self.sessions.iter_mut().find(|s| s.id == session) {
            s.refused.clear();
            s.queued = Some(Queued {
                place,
                model: model.id.into(),
                on,
                waits: String::new(),
            });
        }
        Ok(())
    }

    /// The saved plan of the session `session` leaves the queue. It waits for the owner again.
    fn leave_queue(&mut self, session: u64) -> Result<(), String> {
        let mut all = self.sessions.iter_mut();
        let s = all.find(|s| s.id == session && s.queued.is_some());
        s.ok_or("no such plan in a queue")?.queued = None;
        Ok(())
    }

    /// The queued plan of the session `session` goes right before the one of the session `by` in the queue of their
    /// project, or right `after` it. The places of the queue are given out again, so no other queue changes.
    fn move_queued(&mut self, session: u64, by: u64, after: bool) -> Result<(), String> {
        let root = |id: u64| {
            let s = self.sessions.iter().find(|s| s.id == id)?;
            let of = queue(&s.root, &self.sessions);
            of.iter().any(|s| s.id == id).then(|| s.root.clone())
        };
        let gone = |id: u64| format!("the plan of the session {id} is no longer in the queue");
        let own = root(session).ok_or_else(|| gone(session))?;
        if root(by).ok_or_else(|| gone(by))? != own {
            return Err("each project has a queue of its own".into());
        }
        if session == by {
            return Ok(());
        }
        let line = queue(&own, &self.sessions);
        let places = line.iter().filter_map(|s| Some(s.queued.as_ref()?.place));
        let places: Vec<u64> = places.collect();
        let mut line: Vec<u64> = line.iter().map(|s| s.id).collect();
        line.retain(|id| *id != session);
        let at = line.iter().position(|id| *id == by).unwrap_or(0);
        line.insert(at + usize::from(after), session);
        for (id, place) in line.into_iter().zip(places) {
            let s = self.sessions.iter_mut().find(|s| s.id == id);
            if let Some(q) = s.and_then(|s| s.queued.as_mut()) {
                q.place = place;
                // it is of the one that was first: `ready` says it again
                q.waits.clear();
            }
        }
        Ok(())
    }

    /// The first plan of each queue that nothing holds: its session, and whether it goes on in its conversation. A
    /// first one whose tasks were changed leaves the queue with the reason, and the next one is first. What the others wait
    /// for is kept with them.
    fn ready(&mut self) -> Vec<(u64, bool)> {
        // a restart waits for the agents that run: nothing new begins before it
        if matches!(self.update, Update::Installed(_) | Update::Restarting) {
            return Vec::new();
        }
        let roots = self.sessions.iter().filter(|s| s.queued.is_some());
        let roots: BTreeSet<PathBuf> = roots.map(|s| s.root.clone()).collect();
        let mut ready = Vec::new();
        for root in roots {
            while let Some(first) = queue(&root, &self.sessions).first().copied() {
                let (id, on) = (first.id, first.queued.as_ref().is_some_and(|q| q.on));
                let changed = self.outdated(first);
                let waits = match pauses(&root, &self.sessions) {
                    Some(_) => Some(String::new()),
                    None => {
                        let held = self.held(first);
                        held.or_else(|| self.takes(first).err().filter(|_| on))
                    }
                };
                let Some(s) = self.sessions.iter_mut().find(|s| s.id == id) else {
                    break;
                };
                if !changed.is_empty() {
                    s.queued = None;
                    s.refused = format!("it left the queue: {}", too_old(&changed));
                    continue;
                }
                match (waits, s.queued.as_mut()) {
                    (Some(why), Some(q)) => q.waits = why,
                    // what a terminal said is asked again (`pump`)
                    _ => ready.push((id, on)),
                }
                break;
            }
        }
        ready
    }

    /// The plan the owner saved in `session` is dropped: the session goes on with its tasks when they are planned
    /// again. Returns its open tasks.
    fn drop_saved(&mut self, session: u64) -> Result<Vec<u64>, &'static str> {
        let mut all = self.sessions.iter_mut();
        let s = all.find(|s| s.id == session && s.is_planned());
        let s = s.ok_or("no such session")?;
        s.saved = None;
        s.queued = None;
        s.refused.clear();
        self.after.remove(&session);
        let s = self.sessions.iter().find(|s| s.id == session);
        Ok(s.map_or(Vec::new(), |s| self.open_of(s)))
    }

    /// The owner lets the open tasks of the session go, which has ended: another one may take them.
    fn free(&mut self, session: u64) {
        let of = |s: &&mut Session| s.id == session && s.ended.is_some();
        if let Some(s) = self.sessions.iter_mut().find(of) {
            s.free = true;
            s.queued = None;
        }
    }

    /// Starts the agent that implements the saved plan of the session `session`: in this session and the conversation that
    /// made the plan when the owner chose to go `on` in it, else in a new session, which gets the plan (`begin`). An
    /// error, for the page, when a task of it was changed since or went on in a later session. The
    /// plan stays with this session, for the case that the agent fails.
    fn implement(
        &mut self,
        shared: &Arc<Shared>,
        session: u64,
        on: bool,
        model: &'static Model,
    ) -> Result<String, String> {
        self.refresh();
        let of = |s: &&Session| s.id == session && s.is_planned();
        let s = self.sessions.iter().find(of).ok_or("no such session")?;
        let changed = self.outdated(s);
        if !changed.is_empty() {
            return Err(too_old(&changed));
        }
        if let Some(why) = self.held(s) {
            return Err(why);
        }
        if on {
            self.takes(s)?;
        }
        let (root, saved) = (s.root.clone(), s.saved.clone());
        let marks = saved.iter().flat_map(|p| &p.marks);
        let ids: Vec<u64> = marks.map(|m| m.0).collect();
        if ids.is_empty() {
            return Err(NO_TASK.into());
        }
        self.after.remove(&session);
        let _ = self.leave_queue(session);
        // the agent names the session that has the plan then
        let into = on.then_some(session);
        let work = Work::Implement(into.unwrap_or(self.coming_id()));
        let said = self.start_agent(shared, &root, &ids, work, into, model);
        self.count_logs();
        Ok(said)
    }

    /// Why the plan of the session must not be implemented now (`held`).
    fn held(&self, s: &Session) -> Option<String> {
        let tasks = self
            .sources
            .iter()
            .flat_map(|s| s.doc.tasks.iter().cloned());
        let joined = Document {
            tasks: tasks.collect(),
            ..Document::default()
        };
        let state = (&self.sessions[..], &self.runs[..], &self.planners[..]);
        let home = self.home.as_deref();
        held(s, &self.sources, &Graph::new(&joined), home, state)
    }

    fn outdated(&self, s: &Session) -> Vec<u64> {
        outdated(s, &self.sessions, |id| self.task(id))
    }

    /// The session `session` ends without its work: the saved plan it implements waits for its
    /// start again, with the agent that did not do it; any other session just ends.
    fn give_up(&mut self, session: u64) -> Result<(), &'static str> {
        let saved = self.running(session)?.saved.clone();
        self.end(session)?;
        if let Some(s) = self.sessions.iter_mut().find(|s| s.id == session) {
            s.saved = saved;
            if s.saved.is_some() {
                let begun = s.tasks.iter_mut().filter(|t| t.1 != Status::Done);
                begun.for_each(|t| t.1 = Status::Pending);
            }
        }
        Ok(())
    }

    /// The agent of the running session failed: the session ends without its work and can be continued or
    /// restarted. `left` is why, and what is in its repositories (`Session::left`). The plan it implemented is
    /// kept with its tasks as they are now, for the agent itself changed them: the open ones, and all of them when only the
    /// end of the session was left.
    fn fail(&mut self, session: u64, left: Vec<String>) {
        let plan = self.plans.iter().find(|(g, _)| *g == session);
        let plan = plan.map(|(_, p)| p.clone());
        self.refresh();
        if self.give_up(session).is_err() {
            return;
        }
        if let Some(mut plan) = plan {
            plan.withdraw(None);
            self.unfinished.insert(session, plan);
        }
        let Some(s) = self.sessions.iter().find(|s| s.id == session) else {
            return;
        };
        let open: Vec<u64> = s.tasks.iter().map(|t| t.0).collect();
        let open = open.into_iter();
        let open = open.filter(|id| self.task(*id).is_some_and(|t| t.group() == 0));
        let mut ids: Vec<u64> = open.collect();
        if ids.is_empty() {
            ids = s.tasks.iter().map(|t| t.0).collect();
        }
        let mark = |id: u64| Some((id, self.task(id)?.mark()));
        let marks: Vec<(u64, String)> = ids.into_iter().filter_map(mark).collect();
        if let Some(s) = self.sessions.iter_mut().find(|s| s.id == session) {
            s.left = left;
            s.saved.iter_mut().for_each(|p| p.marks = marks.clone());
        }
    }

    /// The folders an implementation of the session works in, each with its name for the owner: the
    /// repositories of its tasks, and the worktrees of these tasks.
    fn places_of(&self, s: &Session) -> Vec<(String, PathBuf)> {
        let home = self.home.as_deref();
        let g = Graph::new(&Document::default());
        let places = Reach::of(&s.tasks, &self.sources, &g).places.into_iter();
        let mut all: Vec<(String, PathBuf)> = places.map(|p| (index::label(&p, home), p)).collect();
        let trees = home.map(|h| h.join(".tf").join(".worktrees"));
        let dirs = |p: &Path| -> Vec<PathBuf> {
            let all = std::fs::read_dir(p).into_iter().flatten().flatten();
            let mut all: Vec<PathBuf> = all.map(|e| e.path()).filter(|p| p.is_dir()).collect();
            all.sort();
            all
        };
        for tree in trees.iter().flat_map(|t| dirs(t)) {
            let name = tree.file_name().unwrap_or_default().to_string_lossy();
            let mut ids = name.split('-').filter_map(|id| id.parse().ok());
            if ids.any(|id| s.has(id)) {
                all.extend(dirs(&tree).into_iter().map(|p| (tilde(&p, home), p)));
            }
        }
        all
    }

    /// The repositories the running session promised to leave ready for the next plan (`Queue: yes` of the plan
    /// it implements), each with its name, and whether its project commits on the branch that is checked out.
    /// None are named for any other session. A worktree is of the task alone, and may stay as it is.
    fn promised(&self, session: u64) -> (Vec<(String, PathBuf)>, bool) {
        let s = self.running(session).ok();
        let kept = |s: &&Session| s.saved.as_ref().is_some_and(|p| unfit(&p.text).is_none());
        let Some(s) = s.filter(kept) else {
            return (Vec::new(), false);
        };
        let g = Graph::new(&Document::default());
        let places = Reach::of(&s.tasks, &self.sources, &g).places.into_iter();
        let home = self.home.as_deref();
        let all = places.map(|p| (index::label(&p, home), p)).collect();
        let current = config::read(&s.root).is_ok_and(|(c, _)| c.choices[0] == "current");
        (all, current)
    }

    /// The session whose agent failed that a request names.
    fn failed_of(&self, session: u64) -> Result<&Session, String> {
        let found = self.sessions.iter().find(|s| s.id == session);
        found.filter(|s| failed(s, &self.sessions)).ok_or_else(|| {
            format!("the session {session} did not fail, or its tasks went on in a later one")
        })
    }

    /// The agent of a session that failed goes on where it was, in the same session and conversation, with the
    /// model it had.
    fn go_on(&mut self, shared: &Arc<Shared>, session: u64) -> Result<String, String> {
        let s = self.failed_of(session)?;
        self.takes(s)?;
        let plans = s.stage().is_none_or(|x| x <= Stage::Plan);
        if let Some(why) = self.held(s).filter(|_| !plans) {
            return Err(why);
        }
        let (id, root, finalizing) = (s.id, s.root.clone(), s.finalizing);
        let run = self.runs.iter().find(|r| Some(r.n) == s.run);
        let model = run.and_then(|r| models::find(&r.model));
        let mut ids = self.open_of(s);
        if ids.is_empty() {
            ids = s.tasks.iter().map(|t| t.0).collect();
        }
        let plan = self.unfinished.remove(&id);
        let work = Work::GoOn { plans };
        let model = model.unwrap_or(models::DEFAULT);
        let said = self.start_agent(shared, &root, &ids, work, Some(id), model);
        if let Some(s) = self.sessions.iter_mut().find(|s| s.id == id) {
            if s.ended.is_none() {
                s.finalizing = finalizing;
                self.plans.extend(plan.map(|p| (id, p)));
            }
        }
        Ok(said)
    }

    /// The work of a session that failed begins again in a new session with a fresh conversation: its approved plan is
    /// implemented, or its open tasks are planned.
    fn restart(
        &mut self,
        shared: &Arc<Shared>,
        session: u64,
        model: &'static Model,
    ) -> Result<String, String> {
        let s = self.failed_of(session)?;
        let (id, ids) = (s.id, self.open_of(s));
        let said = match s.saved.is_some() {
            true => self.implement(shared, id, false, model),
            false => self.dispatch(shared, &ids, false, model),
        }?;
        self.unfinished.remove(&id);
        Ok(said)
    }

    /// `end` from the page, which lets the open tasks go. A saved plan is over with it only when its agent
    /// ended well and touched a task of it; else it waits for its start again.
    fn end_from_the_page(&mut self, session: u64) -> Result<(), &'static str> {
        let Ok(s) = self.running(session) else {
            self.free(session);
            return Ok(());
        };
        let run = self.runs.iter().find(|r| Some(r.n) == s.run);
        let done = run.is_some_and(|r| r.state == RunState::Done);
        if s.saved.is_some() && !(done && !self.outdated(s).is_empty()) {
            return self.give_up(session);
        }
        self.end(session)?;
        self.free(session);
        Ok(())
    }

    /// The saved plan of the session for the agent that implements it (`tf plan show`): a line
    /// `<task> <mark>` for each task, an empty line and the text.
    fn saved_text(&self, session: u64) -> Result<String, &'static str> {
        let s = self.sessions.iter().find(|s| s.id == session);
        let saved = s.and_then(|s| s.saved.as_ref());
        let saved = saved.ok_or("no such session")?;
        let marks = saved.marks.iter().map(|(id, m)| format!("{id} {m}\n"));
        let left = s.map_or(&[][..], |s| &s.left);
        let left = match left {
            [] => String::new(),
            [why, places @ ..] => {
                let places: String = places.iter().map(|p| format!("* {p}\n")).collect();
                format!(
                    "# What an agent left that worked this plan before and failed\n\nIt ended so: {why}\n{places}\nGo on with that work, on that branch: look at its commits and at what is not committed before you change anything.\n\n"
                )
            }
        };
        Ok(format!(
            "{}\n{left}{}",
            marks.collect::<String>(),
            saved.text
        ))
    }

    /// The last commit and the tasks the commits of `root` wrote after the number `since`.
    fn plan_changes(&self, root: &Path, since: u64) -> String {
        let last = self.changes.last().map_or(0, |c| c.0);
        let ids: Vec<String> = self
            .changes
            .iter()
            .filter(|(n, r, _)| *n > since && r == root)
            .flat_map(|(_, _, ids)| ids.iter().map(u64::to_string))
            .collect();
        format!("{last}\n{}\n", ids.join(" "))
    }

    /// Starts an agent with `model` on the tasks `ids` of one play, and says
    /// what was done: a line `session <id>` for each session that has them now, then a line for each
    /// agent and for each task that is skipped; an error when none is left. With `on` the agent goes on in the
    /// session that has the task and in its conversation, with all of its open tasks; else the tasks of each
    /// project get a new session.
    fn dispatch(
        &mut self,
        shared: &Arc<Shared>,
        ids: &[u64],
        on: bool,
        model: &'static Model,
    ) -> Result<String, String> {
        type Group = (PathBuf, Option<u64>, Vec<u64>);
        let mut groups: Vec<Group> = Vec::new();
        // the tasks no play takes, each with its reason: they are skipped, and named
        let mut skipped: Vec<String> = Vec::new();
        for &id in ids {
            let Some(r) = self.owner(id).map(Path::to_path_buf) else {
                continue;
            };
            if let Some(why) = self.noplay(id) {
                let line = format!("skipped {id}: {}\n", why.text());
                if !skipped.contains(&line) {
                    skipped.push(line);
                }
                continue;
            }
            let s = attached(id, &self.sessions).filter(|_| on);
            let (session, all) = match s {
                Some(s) => (Some(s.id), self.open_of(s)),
                None => (None, vec![id]),
            };
            let r = s.map_or(r, |s| s.root.clone());
            if let Some(Err(why)) = s.map(|s| self.takes(s)) {
                return Err(why);
            }
            match groups.iter_mut().find(|g| g.0 == r && g.1 == session) {
                Some((_, None, v)) if !v.contains(&id) => v.push(id),
                Some(_) => {}
                None => groups.push((r, session, all)),
            }
        }
        if groups.is_empty() {
            return Err(match skipped.is_empty() {
                true => NO_TASK.into(),
                false => format!("no task to play\n{}", skipped.concat()),
            });
        }
        let mut said = String::new();
        let first: Vec<u64> = groups.iter().map(|(_, _, ids)| ids[0]).collect();
        for (r, session, ids) in groups {
            let label = index::label(&r, self.home.as_deref());
            let did = self.start_agent(shared, &r, &ids, Work::Plan(&ids), session, model);
            said.push_str(&format!("{label}: {did}\n"));
        }
        said.push_str(&skipped.concat());
        let holds = |id: &u64| {
            let of = |s: &&Session| s.ended.is_none() && s.tasks.iter().any(|(t, _)| t == id);
            Some(format!("session {}\n", self.sessions.iter().find(of)?.id))
        };
        let sessions = first.iter().filter_map(holds).collect::<String>();
        let session = sessions
            .lines()
            .next()
            .and_then(|l| l.strip_prefix("session "));
        if let Some(session) = session.and_then(|g| g.parse().ok()) {
            self.take_groom(ids, session);
        }
        Ok(sessions + &said)
    }

    /// The folder Claude Code is started in for the conversation `claude` (empty for a new one) of a session of
    /// the home folder `root`, for it finds one only from the folder it was started in; and the folders of the skills it
    /// does not find there.
    fn place_of(&self, claude: &str, root: &Path) -> (PathBuf, Vec<PathBuf>) {
        let home = self.home.as_deref();
        let folder = home.filter(|_| !claude.is_empty());
        let folder = folder.and_then(|home| transcript::folder(home, claude));
        let folder = folder.unwrap_or(root.to_path_buf());
        let entries = home.map(index::read).unwrap_or_default();
        let dirs = skills::beyond(&folder, home, &entries);
        (folder, dirs)
    }

    /// Starts the shell line `line` in the background, with the `PATH` of the owner and the variables `env`; what
    /// it prints goes to the file `log`.
    fn spawn(
        &self,
        line: &str,
        folder: &Path,
        log: &Path,
        stdin: Stdio,
        env: &[(&str, String)],
    ) -> std::io::Result<std::process::Child> {
        std::fs::create_dir_all(&self.starter.logs)?;
        let out = std::fs::File::create(log)?;
        let mut cmd = Command::new("sh");
        cmd.args(["-c", line])
            .current_dir(folder)
            .stdin(stdin)
            .stdout(out.try_clone()?)
            .stderr(out);
        clean_env(&mut cmd, self.starter.path.as_deref());
        cmd.envs(env.iter().map(|(k, v)| (k, v)));
        // the agent and what it starts are one group: `tf resume` ends all of it
        std::os::unix::process::CommandExt::process_group(&mut cmd, 0);
        cmd.spawn()
    }

    /// Starts the agent of the server on the tasks `ids` of the home folder `root`, in the
    /// background, and registers its session. A start that fails is a failed run: it is on the
    /// page, in the history. With `into` it goes on in that session, which runs again (`reopen`), and in its
    /// conversation; else it has a new one of each. Returns what was done, in a few words.
    fn start_agent(
        &mut self,
        shared: &Arc<Shared>,
        root: &Path,
        ids: &[u64],
        work: Work,
        into: Option<u64>,
        model: &'static Model,
    ) -> String {
        let Start { logs, path_of, .. } = self.starter.clone();
        // the number of a run is the time, pushed on when two start in one second
        let n = now().max(self.runs.last().map_or(0, |r| r.n + 1));
        let log = logs.join(format!("{n}.log"));
        let of = into.and_then(|id| self.sessions.iter().find(|s| s.id == id));
        let old = of.and_then(|s| s.claude.clone());
        let (folder, dirs) = self.place_of(old.as_deref().unwrap_or_default(), root);
        let again = old.is_some();
        let conversation = old.unwrap_or_else(claude::new_session);
        let tf = std::env::current_exe().unwrap_or_else(|_| "tf".into());
        let line = claude::start_line(work, model, &conversation, again, &tf, &dirs);
        let env = [
            ("TF_AGENT", "claude".to_string()),
            ("TF_AGENT_RUN", n.to_string()),
        ];
        let spawned = self.spawn(&line, &folder, &log, Stdio::null(), &env);
        let mut run = Run {
            n,
            agent: "claude".into(),
            state: match work {
                Work::Plan(_) | Work::GoOn { plans: true } => RunState::Planning,
                Work::Implement(_) | Work::GoOn { plans: false } => RunState::Implementing,
            },
            log: log.clone(),
            note: String::new(),
            model: model.id.into(),
        };
        let child = match spawned {
            Ok(child) => Some(child),
            Err(e) => {
                run.state = RunState::Failed;
                run.note = format!("cannot start `{line}` in {}: {e}", folder.display());
                None
            }
        };
        self.runs.push(run);
        let session = match into {
            Some(session) => {
                self.reopen(session, ids, Some(n), Some(&conversation));
                self.count_logs();
                self.groom_drafts(session);
                Ok(session)
            }
            None => self.begin(ids, Some(root), Some(n), Some(&conversation)),
        };
        // what its hooks said of the run before is over
        if into.is_some() {
            self.planners.retain(|p| p.claude != conversation);
        }
        let Ok(session) = session else {
            self.runs.retain(|r| r.n != n);
            return "no known task".into();
        };
        match child {
            Some(child) => {
                self.procs.insert(n, child.id());
                let shared = Arc::clone(shared);
                thread::spawn(move || watch(&shared, child, n, &path_of));
                "started claude".into()
            }
            None => {
                let why = self.runs.iter().find(|r| r.n == n);
                self.fail(session, why.map(|r| r.note.clone()).into_iter().collect());
                "could not start claude".into()
            }
        }
    }
}

/// How long a queue rests after Claude Code said that a terminal has the conversation of its first plan.
const REST: Duration = Duration::from_secs(30);

/// Starts what the queues have ready (`State::ready`): called at every poll of the files, so also after the end of
/// each session and agent. `rests` says until when the plan of a session is not asked about again.
fn pump(shared: &Arc<Shared>, rests: &mut HashMap<u64, Instant>) {
    let ready = shared.state.lock().unwrap().ready();
    rests.retain(|_, until| *until > Instant::now());
    for (id, on) in ready {
        if rests.contains_key(&id) {
            continue;
        }
        let open = if on { closed(shared, id).err() } else { None };
        let mut st = shared.state.lock().unwrap();
        if open.is_some() {
            rests.insert(id, Instant::now() + REST);
        }
        // the owner may have started it, taken it out or put another one before it meanwhile
        let s = st.sessions.iter().find(|s| s.id == id);
        let first = s.filter(|s| {
            queue(&s.root, &st.sessions)
                .first()
                .is_some_and(|f| f.id == id)
        });
        let Some(mut q) = first.and_then(|s| s.queued.clone()) else {
            continue;
        };
        let model = models::find(&q.model).unwrap_or(models::DEFAULT);
        let said = match open {
            Some(why) => Err(why),
            None => st.implement(shared, id, q.on, model).map(|_| ()),
        };
        // it keeps its place, and is looked at again
        if let Err(why) = said {
            q.waits = why;
            let s = st.sessions.iter_mut().find(|s| s.id == id);
            s.into_iter().for_each(|s| s.queued = Some(q.clone()));
        }
        st.render_and_tell(shared);
    }
}

/// Makes `cmd` start the same whoever started the server: with the `PATH` `path` of the owner's shell
/// (None: the one of the server), and not as the child of the agent whose shell that was.
pub(crate) fn clean_env(cmd: &mut Command, path: Option<&str>) {
    if let Some(path) = path {
        cmd.env("PATH", path);
    }
    for (key, _) in std::env::vars_os() {
        let name = key.to_string_lossy();
        if ["CLAUDE", "TF_AGENT", "TF_TALK"]
            .iter()
            .any(|x| name.starts_with(x))
        {
            cmd.env_remove(&key);
        }
    }
}

/// Starts the calls of the session hooks as they come (`State::points`), each in a thread of its own.
fn run_hooks(shared: &Arc<Shared>) {
    loop {
        let st = shared.state.lock().unwrap();
        let none = |st: &mut State| !st.hooks_wait();
        let mut st = shared.changed.wait_while(st, none).unwrap();
        for c in st.calls.iter_mut().filter(|c| !c.runs) {
            c.runs = true;
            let (n, shared) = (c.n, Arc::clone(shared));
            thread::spawn(move || run_call(&shared, n));
        }
        for d in st.drafts.iter_mut().filter(|d| !d.begun) {
            d.begun = true;
            let (n, shared) = (d.n, Arc::clone(shared));
            thread::spawn(move || run_draft(&shared, n));
        }
    }
}

/// The task `t` as a call reads it.
fn groom_card(t: &Task) -> groom::Card {
    let letter = match t.kind {
        Kind::Question => 'C',
        _ => 'A',
    };
    let mut notes = t.notes();
    notes.retain(|n| n.0 == letter);
    groom::Card {
        id: t.id.unwrap_or(0),
        title: bare_title(&t.title).to_string(),
        state: t.pic.map_or("", Pic::name).into(),
        tags: t.tags.clone(),
        text: t.description(),
        note: notes.pop().map_or(String::new(), |n| n.1),
    }
}

/// Why a task is not groomed when no hook does it.
const NO_GROOM: &str = "the hook `groom` is switched off: `tf session hooks` lists the hooks";

/// How long a grooming may take: the owner may pick a large model, which writes longer than the small one.
const GROOM_LIMIT: Duration = Duration::from_secs(300);

/// The id of the model a grooming is asked for: empty, the one of its hook, when `text` names none.
fn groom_model(text: &str) -> Result<&'static str, String> {
    match text.trim() {
        "" => Ok(""),
        t => {
            let m = models::find(t).ok_or(format!("no such model: {t}"))?;
            Ok(m.id)
        }
    }
}

/// `POST /grooming[?model=<id>]` (body: the ids) starts a grooming for the tasks that may be groomed, and says `session
/// <session>` for each session that has them. `POST /grooming/<id>/regroom[?model=<id>]` starts it for an open task, with the words of the
/// owner that say what to change. `POST /grooming/<session>/<id>/<what>`, for a task of a session: `edit` (the rework as `plan::prepare_body` writes it),
/// `again[?model=<id>]` (the words of the owner), `discard`, and `accept` (`todo`, `backlog` or `rip`), which has `tf
/// prepare` write the result: the server itself writes no `tf.md`.
fn grooming_request(
    s: &mut TcpStream,
    shared: &Shared,
    method: &str,
    (path, query): (&str, &str),
    body: &str,
) -> std::io::Result<()> {
    let parts: Vec<&str> = path.trim_start_matches('/').split('/').collect();
    let session = |g: &str| g.parse::<u64>().map_err(|_| "bad session id".to_string());
    let model = query.split('&').find_map(|p| p.strip_prefix("model="));
    let model = match groom_model(model.unwrap_or("")) {
        Ok(model) => model,
        Err(e) => return respond(s, "409 Conflict", "text/plain", e.as_bytes()),
    };
    let said = match (method, parts.as_slice()) {
        ("POST", ["grooming"]) => {
            let mut st = shared.state.lock().unwrap();
            let goals = st.start_grooming(&ids_of(body).unwrap_or_default(), model, "");
            st.render_and_tell(shared);
            match goals.is_empty() {
                true => Err(
                    "only a draft or a task of the backlog that no running session has is groomed"
                        .into(),
                ),
                false => Ok(goals.iter().map(|g| format!("session {g}\n")).collect()),
            }
        }
        ("POST", ["grooming", g, "regroom"]) => session(g).and_then(|g| {
            let words = body.trim();
            if words.is_empty() {
                return Err("say what to change".into());
            }
            let mut st = shared.state.lock().unwrap();
            let started = st.start_grooming(&[g], model, words);
            st.render_and_tell(shared);
            match started.first() {
                Some(session) => Ok(format!("session {session}\n")),
                None => {
                    Err("only an open task that no running session has is groomed again".into())
                }
            }
        }),
        ("POST", ["grooming", g, id, "accept"]) => {
            let of = session(g).and_then(|g| Ok((g, session(id)?)));
            of.and_then(|(g, id)| accept(shared, g, id, body.trim()))
        }
        ("POST", ["grooming", g, id, what @ ("edit" | "again" | "discard")]) => session(g)
            .and_then(|g| {
                let id = session(id)?;
                let mut st = shared.state.lock().unwrap();
                let done = match *what {
                    "edit" => plan::parse_prepare(body)
                        .map_err(String::from)
                        .and_then(|d| st.groom_edit(g, id, d)),
                    "again" => st.groom_again(g, id, body, model),
                    _ => st.discard(g, id).map_err(String::from),
                };
                st.render_and_tell(shared);
                done.map(|()| "ok".to_string())
            }),
        _ => return respond(s, "404 Not Found", "text/plain", b"not found"),
    };
    match said {
        Ok(text) => respond(s, "200 OK", "text/plain", text.as_bytes()),
        Err(e) => respond(s, "409 Conflict", "text/plain", e.as_bytes()),
    }
}

/// Writes the groomed task `id` of the session `session` with `tf prepare`. The state is not locked while it runs.
fn accept(shared: &Shared, session: u64, id: u64, to: &str) -> Result<String, String> {
    let mut st = shared.state.lock().unwrap();
    let work = st.groom_accept(session, id, to);
    let (tf, home) = (st.starter.tf.clone(), st.home.clone());
    st.render_and_tell(shared);
    drop(st);
    let (root, args, desc) = work?;
    let done = run_tf(&tf, home.as_deref(), &root, &args, &desc).map(|_| ());
    let mut st = shared.state.lock().unwrap();
    st.groom_written(session, id, &done);
    st.render_and_tell(shared);
    done.map(|()| "ok".to_string())
}

/// `POST /task/<id>/edit`: has `tf edit` write the title and the description the owner typed for a draft or a task
/// of the backlog. The body is a JSON object with them (`title`, `desc`) and with the ones the owner started from
/// (`was_title`, `was_desc`): when the file has others by now nothing is written. The state is not locked while
/// `tf` runs.
fn edit_task(shared: &Shared, path: &str, body: &str) -> Result<String, String> {
    let id = path.strip_prefix("/task/");
    let id = id.and_then(|p| p.strip_suffix("/edit")?.parse::<u64>().ok());
    let id = id.ok_or("no such request")?;
    let v: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
    let text = |name: &str| v[name].as_str().ok_or(format!("`{name}` is missing"));
    let (title, desc) = (text("title")?.trim(), groom::safe(text("desc")?));
    if title.is_empty() || title.contains(['\n', '\r']) {
        return Err("the title is one non-empty line".into());
    }
    if is_flag(title) {
        return Err(format!("`{title}` is an option of `tf edit`, not a title"));
    }
    let mut st = shared.state.lock().unwrap();
    st.refresh();
    let task = st.task(id).ok_or(NO_TASK)?;
    let may = task
        .pic
        .is_some_and(|p| p != Pic::Todo && groomable(p, task.kind, id, &st.sessions, &st.runs));
    if !may {
        return Err(
            "only a draft or a task of the backlog that no running session has is edited".into(),
        );
    }
    if bare_title(&task.title) != text("was_title")? || task.description() != text("was_desc")? {
        return Err("the task was changed since: cancel, and edit it as it is now".into());
    }
    let root = st.owner(id).map(Path::to_path_buf).ok_or(NO_TASK)?;
    let (tf, home) = (st.starter.tf.clone(), st.home.clone());
    drop(st);
    let mut args = ["edit", &id.to_string(), "--title", title]
        .map(String::from)
        .to_vec();
    // a description that is as it was keeps its lines
    if text("desc")? != text("was_desc")? {
        args.extend(["-d", "-"].map(String::from));
    }
    run_tf(&tf, home.as_deref(), &root, &args, &desc)?;
    let mut st = shared.state.lock().unwrap();
    st.refresh();
    let n = st.changes.last().map_or(1, |c| c.0 + 1);
    st.changes.push((n, root, vec![id]));
    st.render_and_tell(shared);
    Ok("ok".into())
}

/// The task the owner typed in the window of the page: the first line of the body of `POST /new`, a JSON object.
/// The bytes of its images follow, one after the other.
struct Typed {
    /// The project, by its label (`index::label`).
    root: String,
    title: String,
    desc: String,
    tags: Vec<String>,
    /// The ids of the tasks that block it, that it blocks and that it came from.
    after: Vec<u64>,
    before: Vec<u64>,
    cause: Vec<u64>,
    kind: Kind,
    /// None when the owner set none.
    priority: Option<Priority>,
    /// Groom it at once.
    groom: bool,
    /// The model of the grooming (`groom_model`).
    model: String,
    /// The names and the sizes of the images.
    images: Vec<(String, usize)>,
    /// The key it has among the unfinished ones (`Store::drafts`), if it has one.
    draft: Option<u64>,
}

impl Typed {
    fn parse(body: &str) -> Option<Typed> {
        let v: serde_json::Value = serde_json::from_str(body).ok()?;
        let text = |name: &str| v[name].as_str().map(str::to_string);
        let tags = v["tags"].as_array().into_iter().flatten();
        let links = |name: &str| -> Option<Vec<u64>> {
            let all = v[name].as_array().into_iter().flatten();
            all.map(serde_json::Value::as_u64).collect()
        };
        let images = v["images"].as_array().into_iter().flatten();
        let image = |i: &serde_json::Value| {
            let size = usize::try_from(i["size"].as_u64()?).ok()?;
            Some((i["name"].as_str()?.to_string(), size))
        };
        Some(Typed {
            draft: v["draft"].as_u64(),
            images: images.map(image).collect::<Option<_>>()?,
            root: text("root")?,
            title: text("title")?,
            desc: text("desc").unwrap_or_default(),
            tags: tags
                .map(|t| t.as_str().map(str::to_string))
                .collect::<Option<_>>()?,
            after: links("after")?,
            before: links("before")?,
            cause: links("cause")?,
            kind: match &v["type"] {
                serde_json::Value::Null => Kind::Task,
                t => t.as_str().and_then(|t| {
                    let all = [Kind::Task, Kind::Bug, Kind::Question, Kind::Job];
                    all.into_iter().find(|k| k.name() == t)
                })?,
            },
            priority: match &v["priority"] {
                serde_json::Value::Null => None,
                p => Some(p.as_str().and_then(Priority::named)?),
            },
            groom: v["groom"].as_bool().unwrap_or(false),
            model: text("model").unwrap_or_default(),
        })
    }
}

/// The arguments of `tf new` for a typed task. Without `--agent`, so it is a draft, but for a job.
fn new_args(t: &Typed, described: bool) -> Result<Vec<String>, String> {
    let title = t.title.trim();
    if title.is_empty() || title.contains(['\n', '\r']) {
        return Err("the title is one non-empty line".into());
    }
    if is_flag(title) {
        return Err(format!("`{title}` is an option of `tf new`, not a title"));
    }
    t.tags.iter().try_for_each(|t| check_tag(t))?;
    // a word that is an option would be read as one
    if let Some(tag) = t.tags.iter().find(|t| is_flag(t)) {
        return Err(format!("`{tag}` is not a valid tag"));
    }
    if t.kind == Kind::Job && t.groom {
        return Err("a job is not groomed".into());
    }
    let mut args = vec!["new".to_string(), title.to_string()];
    match t.kind {
        Kind::Task => {}
        Kind::Bug => args.push("--bug".into()),
        Kind::Question => args.push("-q".into()),
        Kind::Job => args.push("--job".into()),
    }
    if let Some(p) = t.priority {
        args.extend(["--priority", p.name()].map(String::from));
    }
    if !t.tags.is_empty() {
        args.push("-t".into());
        args.extend(t.tags.iter().cloned());
    }
    // `tf new` refuses an id that is not there and a cycle
    for (option, ids) in [
        ("--after", &t.after),
        ("--before", &t.before),
        ("--cause", &t.cause),
    ] {
        if !ids.is_empty() {
            args.push(option.into());
            args.extend(ids.iter().map(u64::to_string));
        }
    }
    if described {
        args.extend(["-d", "-"].map(String::from));
    }
    Ok(args)
}

/// `POST /new`: has `tf new` write the task the owner typed, a draft (a job is none). Says `task <id>`, and with `groom` on
/// the next line `session <id>`, or why it is not groomed. Its images are stored beside the `tf.md`, and its
/// description links to them; when `tf` fails they are gone again. The state is not locked while `tf` runs.
fn new_task(shared: &Shared, body: &[u8]) -> Result<String, String> {
    let line = body.iter().position(|b| *b == b'\n').unwrap_or(body.len());
    let (head, rest) = body.split_at(line);
    let t = Typed::parse(&String::from_utf8_lossy(head)).ok_or("the body is no task")?;
    let images = images::split(t.images.clone(), rest.get(1..).unwrap_or_default())?;
    let mut desc = groom::safe(&t.desc);
    let args = new_args(&t, !desc.is_empty() || !images.is_empty())?;
    let model = groom_model(&t.model)?;
    let st = shared.state.lock().unwrap();
    let home = st.home.clone();
    let mut roots = st.sources.iter().map(|s| &s.root);
    let root = roots.find(|r| index::label(r, home.as_deref()) == t.root);
    let root = root.cloned();
    let tf = st.starter.tf.clone();
    drop(st);
    let root = root.ok_or_else(|| format!("no registered project `{}`", t.root))?;
    let (stored, lines) = images::store(&root, &images, now())?;
    for line in lines {
        // a paragraph each: lines of one would be joined
        let gap = if desc.is_empty() { "" } else { "\n\n" };
        desc.push_str(&format!("{gap}{line}"));
    }
    let said = run_tf(&tf, home.as_deref(), &root, &args, &desc);
    let said = said.inspect_err(|_| images::remove(&stored))?;
    let id = said.lines().find_map(|l| l.strip_prefix("created "));
    let id: u64 = id
        .and_then(|i| i.trim().parse().ok())
        .ok_or("`tf new` did not say the id of the task")?;
    let mut st = shared.state.lock().unwrap();
    if let (Some(key), Some(store)) = (t.draft, st.store.as_mut()) {
        // the task is there: a text that stays in the stack is no reason to say that it is not
        if let Err(e) = store.drop_draft(key) {
            eprintln!("tf ui: the unfinished tasks: {e}");
        }
    }
    st.refresh();
    let mut out = format!("task {id}\n");
    if t.groom {
        out += &match st.start_grooming(&[id], model, "").is_empty() {
            true => "the task is created, and it cannot be groomed now\n".to_string(),
            false => format!("session {id}\n"),
        };
    }
    st.render_and_tell(shared);
    Ok(out)
}

/// The unfinished new tasks of the page: `GET /drafts` (a JSON array, the last one first), `POST /drafts` (the body
/// of `POST /new` with the key `draft`, put on the top; says the array) and `GET /drafts/<key>/images` (the bytes of
/// its images, one after the other). They are kept in the store only.
fn drafts(
    s: &mut TcpStream,
    shared: &Shared,
    method: &str,
    path: &str,
    body: &[u8],
) -> std::io::Result<()> {
    let list = |store: &Store| -> Result<Vec<u8>, String> {
        let all = store.drafts()?.into_iter().filter_map(|(key, head)| {
            let mut v: serde_json::Value = serde_json::from_str(&head).ok()?;
            v["draft"] = key.into();
            Some(v)
        });
        Ok(serde_json::Value::Array(all.collect())
            .to_string()
            .into_bytes())
    };
    let line = body.iter().position(|b| *b == b'\n').unwrap_or(body.len());
    let (head, rest) = body.split_at(line);
    let head = String::from_utf8_lossy(head);
    let bad = "400 Bad Request";
    let kept = match method {
        "POST" if path == "/drafts" => {
            let typed = Typed::parse(&head).ok_or("the body is no task".to_string());
            let kept = typed.and_then(|t| {
                let key = t.draft.filter(|k| i64::try_from(*k).is_ok());
                let images = images::split(t.images, rest.get(1..).unwrap_or_default())?;
                Ok((key.ok_or("the task has no key")?, images))
            });
            match kept {
                Ok(kept) => Some(kept),
                Err(e) => return respond(s, bad, "text/plain", e.as_bytes()),
            }
        }
        "GET" => None,
        _ => return respond(s, "405 Method Not Allowed", "text/plain", b"GET or POST"),
    };
    let key = match path.strip_prefix("/drafts/") {
        None => None,
        Some(of) => match of.strip_suffix("/images").and_then(|k| k.parse().ok()) {
            Some(key) => Some(key),
            None => return respond(s, "404 Not Found", "text/plain", b"not found"),
        },
    };
    let mut st = shared.state.lock().unwrap();
    let Some(store) = st.store.as_mut() else {
        drop(st);
        return match (kept, key) {
            (None, None) => respond(s, "200 OK", "application/json", b"[]"),
            _ => respond(s, "503 Service Unavailable", "text/plain", b"no store"),
        };
    };
    let done = match (kept, key) {
        (Some((key, images)), _) => {
            let bytes: Vec<&[u8]> = images.iter().map(|i| i.bytes).collect();
            let done = store.keep_draft(key, &head, &bytes);
            done.and_then(|()| list(store)).map(Some)
        }
        (None, Some(key)) => store.draft_images(key),
        (None, None) => list(store).map(Some),
    };
    drop(st);
    match done {
        Ok(Some(bytes)) if key.is_some() => {
            respond(s, "200 OK", "application/octet-stream", &bytes)
        }
        Ok(Some(json)) => respond(s, "200 OK", "application/json", &json),
        Ok(None) => respond(s, "404 Not Found", "text/plain", b"it is not kept any more"),
        Err(e) => {
            eprintln!("tf ui: the unfinished tasks: {e}");
            respond(s, "500 Internal Server Error", "text/plain", e.as_bytes())
        }
    }
}

/// `POST /propose`: has the hook `propose` say the title, the tags and the links of the task the owner types, the
/// body as the one of `POST /new`. Says them as JSON; nothing is kept. The state is not locked while Claude Code
/// answers.
fn propose(shared: &Shared, body: &str) -> Result<String, String> {
    let t = Typed::parse(body).ok_or("the body is no task")?;
    let st = shared.state.lock().unwrap();
    let home = st.home.as_deref();
    let mut sources = st.sources.iter();
    let source = sources.find(|s| index::label(&s.root, home) == t.root);
    let source = source.ok_or_else(|| format!("no registered project `{}`", t.root))?;
    let root = source.root.clone();
    let entries = home.map(index::read).unwrap_or_default();
    let (hooks, _) = session_hook::find(&root, home, &entries);
    let mut hooks = hooks.into_iter().filter(|h| h.1.is_none());
    let hook = hooks.find(|(h, _)| h.name == groom::PROPOSE && h.on.contains(&Point::Typing));
    let (hook, _) = hook
        .filter(|_| st.starter.hooks)
        .ok_or("the hook `propose` is switched off")?;
    let input = groom::Task {
        task: groom::Card {
            title: t.title.trim().into(),
            state: Pic::Draft.name().into(),
            tags: t.tags.clone(),
            text: t.desc.clone(),
            ..groom::Card::default()
        },
        kind: t.kind,
        tags: st.tags_of(&root),
        others: source.doc.tasks.iter().map(groom_card).collect(),
        ..groom::Task::default()
    };
    let path = st.starter.path.clone();
    drop(st);
    let prompt = (hook.prompt.as_str(), hook.model.as_str());
    let text = input.text_at(Point::Typing.name());
    let said = service::call(prompt, text, &root, path.as_deref(), service::LIMIT)?;
    let st = shared.state.lock().unwrap();
    let tag = |x: &str| input.tags.contains_key(x) && !t.tags.iter().any(|t| t == x);
    let all = Groomed::proposed(&said.text, tag, |id| st.known(id));
    let (all, links) = all.ok_or("the answer of the model has no title")?;
    let one = |l: &groom::Tie| serde_json::json!({"id": l.id, "as": l.link, "sure": l.sure});
    let links: Vec<serde_json::Value> = links.iter().map(one).collect();
    Ok(serde_json::json!({"title": all.title, "tags": all.links.tags, "links": links}).to_string())
}

/// The value of `name` in the query of a request, decoded (`%2F`); empty when it is not there.
fn queried(query: &str, name: &str) -> String {
    let mut parts = query.split('&').filter_map(|p| p.split_once('='));
    let value = parts.find(|(k, _)| *k == name).map_or("", |(_, v)| v);
    let (mut out, mut rest) = (Vec::new(), value.as_bytes());
    while let Some((first, more)) = rest.split_first() {
        let hex = more.get(..2).filter(|_| *first == b'%');
        let hex = hex.and_then(|h| std::str::from_utf8(h).ok());
        let byte = hex.and_then(|h| u8::from_str_radix(h, 16).ok());
        out.push(byte.unwrap_or(*first));
        rest = if byte.is_some() { &more[2..] } else { more };
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The project and the settings of a `POST /config`: `{"root": "dev/a", "set": {"push": "never"}}`.
fn settings_of(body: &str) -> Result<(String, Vec<(String, String)>), String> {
    let v: serde_json::Value = serde_json::from_str(body).map_err(|e| e.to_string())?;
    let root = v["root"].as_str().ok_or("no `root` in the body")?;
    let set = v["set"].as_object().ok_or("no `set` in the body")?;
    Ok((root.to_string(), texts_of(set)?))
}

/// The settings of a JSON object: every value is a text.
fn texts_of(
    set: &serde_json::Map<String, serde_json::Value>,
) -> Result<Vec<(String, String)>, String> {
    let one = |(k, v): (&String, &serde_json::Value)| {
        let v = v.as_str().ok_or_else(|| format!("`{k}` is no text"))?;
        Ok((k.clone(), v.to_string()))
    };
    set.iter().map(one).collect()
}

/// Writes the settings `set` of the registered project `label`, none to only read them. Returns them all as JSON,
/// with the path of their file.
fn configure(shared: &Shared, label: &str, set: &[(String, String)]) -> Result<String, String> {
    let st = shared.state.lock().unwrap();
    let home = st.home.as_deref();
    let mut sources = st.sources.iter();
    let source = sources.find(|s| index::label(&s.root, home) == label);
    let source = source.ok_or_else(|| format!("no registered project `{label}`"))?;
    if Some(source.root.as_path()) == home {
        return Err("the `.tf` of $HOME has no settings".into());
    }
    let root = source.root.clone();
    drop(st);
    if !set.is_empty() {
        config::write(&root, set)?;
    }
    let (config, written) = config::read(&root)?;
    let mut json = serde_json::json!({
        "path": config::path(&root).display().to_string(),
        "written": written,
        config::COMMANDS: config.commands,
        config::OWN: config.own,
    });
    for ((key, _), value) in config::CHOICES.iter().zip(config.choices) {
        json[*key] = value.into();
    }
    Ok(json.to_string())
}

/// What the page asks before a folder is seeded: `GET /seed/repos` and `GET /seed/folders?path=` say the folders
/// it may name, `GET /seed?path=` what is in one of them. The walk of the disk holds nobody up: the state is not
/// locked meanwhile.
fn seed_asked(shared: &Shared, path: &str, query: &str) -> Result<String, String> {
    let st = shared.state.lock().unwrap();
    let home = st.home.clone().ok_or("$HOME is not set")?;
    let programs = programs(&st.starter);
    drop(st);
    let typed = queried(query, "path");
    match path {
        "/seed/repos" => return Ok(serde_json::json!(seed::repos(&home)).to_string()),
        "/seed/folders" => return Ok(serde_json::json!(seed::folders(&home, &typed)).to_string()),
        "/seed" => {}
        _ => return Err("no such request".into()),
    }
    let place = seed::look_below(&home, &typed)?;
    let (config, _) = config::read(&place.root)?;
    let mut set = serde_json::json!({config::COMMANDS: config.commands, config::OWN: config.own});
    for ((key, _), value) in config::CHOICES.iter().zip(config.choices) {
        set[*key] = value.into();
    }
    let json = serde_json::json!({
        "root": index::label(&place.root, Some(&home)),
        "exists": place.exists,
        "git": place.git,
        "tf": place.tf,
        "registered": place.registered,
        "agents": place.agents,
        "claude": place.claude,
        "ignored": place.ignored,
        "agents_text": seed::agents_text(&place.root),
        "codegraph": codegraph::find(programs.as_deref()).is_some(),
        "indexed": codegraph::has(&place.root),
        "install": codegraph::INSTALL,
        "set": set,
    });
    Ok(json.to_string())
}

/// The `PATH` the programs of the owner are looked for in: the one Claude Code gets.
fn programs(starter: &Starter) -> Option<std::ffi::OsString> {
    let own = starter.path.clone().map(std::ffi::OsString::from);
    own.or_else(|| std::env::var_os("PATH"))
}

/// `POST /seed`: seeds the folder `path` as the body says. The state is not locked while the index is made.
fn seed_place(shared: &Shared, body: &str) -> Result<String, String> {
    let v: serde_json::Value = serde_json::from_str(body).map_err(|e| e.to_string())?;
    let typed = v["path"].as_str().ok_or("no `path` in the body")?;
    let set = v["set"].as_object().ok_or("no `set` in the body")?;
    let of = seed::Seed {
        git: v["git"] == true,
        ignore: v["ignore"] == true,
        codegraph: v["codegraph"] == true,
        agents: v["agents"].as_str().map(str::to_string),
        grow: v["grow"] == true,
        settings: texts_of(set)?,
    };
    let st = shared.state.lock().unwrap();
    let home = st.home.clone().ok_or("$HOME is not set")?;
    let programs = programs(&st.starter);
    drop(st);
    let place = seed::look_below(&home, typed)?;
    let dir = if place.exists {
        &place.root
    } else {
        &seed::below(&home, typed)?
    };
    let done = seed::seed(dir, &of, Some(&home), programs.as_deref())?;
    let json = serde_json::json!({
        "root": index::label(&place.root, Some(&home)),
        "made": done.made,
        "task": done.grow,
        "why": done.no_index,
    });
    Ok(json.to_string())
}

/// Runs `tf` with `args` in `root` and `desc` as its input. Returns what it said; an error is what it said
/// first.
fn run_tf(
    tf: &Path,
    home: Option<&Path>,
    root: &Path,
    args: &[String],
    desc: &str,
) -> Result<String, String> {
    let mut cmd = Command::new(tf);
    cmd.args(args)
        .current_dir(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    clean_env(&mut cmd, None);
    if let Some(home) = home {
        cmd.env("HOME", home);
    }
    let mut child = cmd.spawn().map_err(|e| format!("cannot run `tf`: {e}"))?;
    // the input is short: it fits a pipe, and `tf` reads it before it says anything
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(desc.as_bytes());
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if out.status.success() {
        return Ok(String::from_utf8_lossy(&out.stdout).into_owned());
    }
    let said = String::from_utf8_lossy(&out.stderr);
    let line = said.lines().find(|l| !l.trim().is_empty());
    Err(line.map_or_else(|| format!("`tf {}` failed", args[0]), str::to_string))
}

/// How many looks at tasks are kept.
const MOST_GROOMS: usize = 50;

/// How long `tf plan guess` waits for a look that still runs.
pub(crate) const GUESS_WAIT: Duration = Duration::from_secs(30);

/// How long `tf plan groomed` waits for the drafts that are still groomed.
pub(crate) const GROOMED_WAIT: Duration = Duration::from_secs(60);

/// How long a call waits for the transcripts to be read once more.
const READ_WAIT: Duration = Duration::from_secs(5);

/// Makes the call `n` of a session hook, and again for a point that comes while it runs. The state is
/// not locked while Claude Code answers.
fn run_call(shared: &Arc<Shared>, n: u64) {
    loop {
        let mut st = shared.state.lock().unwrap();
        let of = st.calls.iter().find(|c| c.n == n).map(|c| c.session);
        let of = st.sessions.iter().find(|s| Some(s.id) == of);
        if st.store.is_some() && of.is_some_and(|s| s.groomings.is_empty()) {
            // what was said a moment ago belongs to it: one whole reading from now on
            let want = st.passes + 2;
            let late = |st: &mut State| st.passes < want;
            let wait = shared.changed.wait_timeout_while(st, READ_WAIT, late);
            st = wait.unwrap().0;
        }
        let Some((hook, input, dir)) = st.call_of(n) else {
            st.calls.retain(|c| c.n != n);
            return;
        };
        let path = st.starter.path.clone();
        drop(st);
        // a grooming is shown while it is written
        let hears = Arc::clone(shared);
        let heard: service::Heard = Box::new(move |text| {
            let mut st = hears.state.lock().unwrap();
            if st.groom_hears(n, text) {
                st.render_and_tell(&hears);
            }
        });
        let grooms = hook.name == groom::GROOM;
        let said = service::call_ui(
            (&hook.prompt, &hook.model),
            input,
            &dir,
            path.as_deref(),
            if grooms { GROOM_LIMIT } else { service::LIMIT },
            grooms.then_some(heard),
        );
        let mut st = shared.state.lock().unwrap();
        let again = st.called(n, said);
        st.render_and_tell(shared);
        if !again {
            return;
        }
    }
}

/// Makes the call `n` that grooms a draft for the session that plans it. The state is not locked while Claude
/// Code answers.
fn run_draft(shared: &Arc<Shared>, n: u64) {
    let st = shared.state.lock().unwrap();
    let of = st.drafts.iter().find(|d| d.n == n);
    let of = of.and_then(|d| {
        let input = st.grooming_input(d.id, d.kind)?.text();
        Some((d.hook.clone(), input, st.owner(d.id)?.to_path_buf()))
    });
    let path = st.starter.path.clone();
    drop(st);
    let said = match of {
        None => Err(NO_TASK.into()),
        Some((hook, input, dir)) => {
            let hears = Arc::clone(shared);
            let heard: service::Heard = Box::new(move |text| {
                let mut st = hears.state.lock().unwrap();
                if st.draft_hears(n, text) {
                    st.render_and_tell(&hears);
                }
            });
            service::call_ui(
                (&hook.prompt, &hook.model),
                input,
                &dir,
                path.as_deref(),
                GROOM_LIMIT,
                Some(heard),
            )
        }
    };
    let mut st = shared.state.lock().unwrap();
    st.draft_said(n, said);
    st.render_and_tell(shared);
    // the agent that waits for it is woken also when the picture is the same
    shared.changed.notify_all();
}

/// A play of tasks no file has.
const NO_TASK: &str = "no known task";

/// How often the server looks at the agent it started.
const WATCH: Duration = Duration::from_millis(200);

/// Follows the agent the server started until its process ends, and says how it ended: done when
/// its plan was approved, stopped when it was not. `path_of` says whose `PATH` it was started with.
fn watch(shared: &Arc<Shared>, mut child: std::process::Child, n: u64, path_of: &str) {
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Ok(status),
            Ok(None) => thread::sleep(WATCH),
            Err(e) => break Err(e),
        }
    };
    // what an implementation that failed left in its repositories; git may take a while, so the state is not
    // locked then
    let places = {
        let st = shared.state.lock().unwrap();
        let run = st.runs.iter().find(|r| r.n == n);
        let broke = !matches!(&status, Ok(s) if s.success());
        let works = run.is_some_and(|r| r.state == RunState::Implementing && r.note.is_empty());
        let s = st.sessions.iter().find(|s| s.run == Some(n));
        let s = s.filter(|_| broke && works);
        s.map_or(Vec::new(), |s| st.places_of(s))
    };
    let left = places.iter();
    let left = left.filter_map(|(name, p)| Some(format!("{name}: {}", left_in(p)?)));
    let left: Vec<String> = left.collect();
    let mut st = shared.state.lock().unwrap();
    st.procs.remove(&n);
    let hint = "install it or put it on that PATH, then `tf ui restart`";
    let run = st.runs.iter().find(|r| r.n == n);
    let was = run.map(|r| r.state);
    let ended = run.is_some_and(|r| r.note == IN_TERMINAL);
    let (state, note) = match status {
        // whatever the process says of it: Claude Code calls such an end an error
        _ if ended => (RunState::Stopped, IN_TERMINAL.into()),
        Ok(s) if s.success() && was == Some(RunState::Implementing) => {
            (RunState::Done, String::new())
        }
        Ok(s) if s.success() => (RunState::Stopped, NO_PLAN.into()),
        Ok(s) if s.code() == Some(127) => (
            RunState::Failed,
            format!("`claude` is not on the PATH of {path_of}: {hint}"),
        ),
        Ok(s) => (RunState::Failed, format!("the agent ended with {s}")),
        Err(e) => (RunState::Failed, format!("the agent was lost: {e}")),
    };
    if let Some(r) = st.runs.iter_mut().find(|r| r.n == n) {
        r.state = state;
        r.note = note.clone();
    }
    // a failed agent holds no play: its session ends, with its log, and the owner continues or restarts it
    if state == RunState::Failed {
        let session = st
            .sessions
            .iter()
            .find(|s| s.run == Some(n) && s.ended.is_none());
        if let Some(session) = session.map(|s| s.id) {
            st.fail(session, [vec![note], left].concat());
        }
    }
    // a plan that waited for this conversation to be over
    let waits = st.after.iter().find(|(_, (run, _))| *run == n);
    if let Some((session, model)) = waits.map(|(session, (_, model))| (*session, *model)) {
        st.after.remove(&session);
        st.implement_saved(shared, session, true, model);
    }
    st.render_and_tell(shared);
    drop(st);
    // it may have failed for want of a login
    if state == RunState::Failed {
        account::ask(shared);
    }
}

/// Gives the agent that answers in the ended session `session` the `words` of the owner and follows it until it is
/// done. What it printed last says why, when it failed; the answer itself is in the log of the session.
fn listen(
    shared: &Arc<Shared>,
    mut child: std::process::Child,
    session: u64,
    words: &str,
    log: &Path,
) {
    // the pipe is closed after the words: they are all there is
    let told = child
        .stdin
        .take()
        .map(|mut to| to.write_all(words.as_bytes()));
    let status = child.wait();
    let mut st = shared.state.lock().unwrap();
    let talk = match status {
        Ok(s) if s.success() => Talk::No,
        Ok(s) => {
            let said = std::fs::read_to_string(log).unwrap_or_default();
            let last = said.lines().rfind(|l| !l.trim().is_empty());
            let last: String = last.unwrap_or_default().chars().take(300).collect();
            Talk::Failed(format!("the agent ended with {s}: {last}"))
        }
        Err(e) => Talk::Failed(format!("the agent was lost: {e}")),
    };
    let talk = match told {
        Some(Err(e)) if talk == Talk::No => Talk::Failed(format!("the agent did not read it: {e}")),
        _ => talk,
    };
    let fine = talk == Talk::No;
    let s = st.sessions.iter_mut().find(|s| s.id == session);
    let claude = s.and_then(|s| {
        s.talk = talk;
        s.claude.clone()
    });
    // it was told to start no session: one it did start has nobody to work in it now
    if let Some(id) = claude.and_then(|c| st.session_of(&c)) {
        let _ = st.give_up(id);
    }
    st.render_and_tell(shared);
    drop(st);
    if !fine {
        account::ask(shared);
    }
}

pub(crate) struct Shared {
    /// The port the server listens on: the only host and origin it answers to.
    port: u16,
    pub(crate) state: Mutex<State>,
    changed: Condvar,
    /// The pages that are connected: the open `/events` streams.
    pages: AtomicUsize,
    /// The native windows among them.
    windows: AtomicUsize,
    /// What the window shows (`ui/src/seen.rs`), for `tf ui --web`; empty while none is connected.
    view: Mutex<String>,
    /// The unix time the browser was last opened for this server; 0 when never.
    opened: AtomicU64,
    /// The server ends at once: each page is told.
    stopping: AtomicBool,
}

fn respond(s: &mut TcpStream, status: &str, ctype: &str, body: &[u8]) -> std::io::Result<()> {
    write!(
        s,
        "HTTP/1.1 {status}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    s.write_all(body)
}

/// `GET /events`; with `native=1` the page is in the native window.
fn events(s: &mut TcpStream, shared: &Arc<Shared>, native: bool) -> std::io::Result<()> {
    /// A page is connected while its stream is served.
    struct Page<'a>(&'a AtomicUsize);
    impl Drop for Page<'_> {
        fn drop(&mut self) {
            self.0.fetch_sub(1, Ordering::SeqCst);
        }
    }
    shared.pages.fetch_add(1, Ordering::SeqCst);
    let _page = Page(&shared.pages);
    /// So is a window; the last one takes its view with it.
    struct Window<'a>(&'a Shared);
    impl Drop for Window<'_> {
        fn drop(&mut self) {
            let mut view = self.0.view.lock().unwrap();
            if self.0.windows.fetch_sub(1, Ordering::SeqCst) == 1 {
                view.clear();
            }
        }
    }
    let _window = native.then(|| {
        shared.windows.fetch_add(1, Ordering::SeqCst);
        Window(shared)
    });
    account::ask(shared);
    s.write_all(
        b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
    )?;
    // the page may have been away: it loads the graph with every stream it opens. A stream that is
    // lost is opened again well before `NO_PAGE` is over
    let mut seen = shared.state.lock().unwrap().version;
    s.write_all(format!("retry: 1000\nevent: graph\ndata: {seen}\n\n").as_bytes())?;
    loop {
        let (guard, timeout) = shared
            .changed
            .wait_timeout_while(shared.state.lock().unwrap(), KEEP_ALIVE, |st| {
                st.version == seen && !shared.stopping.load(Ordering::SeqCst)
            })
            .unwrap();
        if shared.stopping.load(Ordering::SeqCst) {
            drop(guard);
            s.write_all(b"event: stopped\ndata:\n\n")?;
            return s.flush();
        }
        if timeout.timed_out() {
            drop(guard);
            // an event, not a comment: the page has to see that the stream lives
            s.write_all(b"event: beat\ndata:\n\n")?;
        } else {
            seen = guard.version;
            drop(guard);
            s.write_all(format!("event: graph\ndata: {seen}\n\n").as_bytes())?;
        }
        s.flush()?;
    }
}

/// What the page is told when it asks to end a session it may not end.
const PAGE_ENDS: &str = "the page ends only the session of an agent the ui started, with its plan ready or its process ended, and not resumed: `tf session end <session>` ends another";

/// The largest body a request may carry: a list of ids, never more.
const MAX_BODY: usize = 64 * 1024;

/// The largest new task: its text and its images.
const MAX_NEW: usize = MAX_BODY + images::MOST_ALL;

/// The largest layout a page may send at once: a line for every card of both tabs.
const MAX_LAYOUT: usize = 4 * 1024 * 1024;

/// `GET /layout` (the layout the owner made on the page, as the lines of `store`) and
/// `POST /layout` (body: lines that change it). It is kept in the store only; a server with no
/// store has none to give and says that it keeps none.
fn layout(s: &mut TcpStream, shared: &Shared, method: &str, body: &str) -> std::io::Result<()> {
    let mut st = shared.state.lock().unwrap();
    let Some(store) = st.store.as_mut() else {
        return match method {
            "GET" => respond(s, "200 OK", "text/plain", b""),
            _ => respond(s, "503 Service Unavailable", "text/plain", b"no store"),
        };
    };
    let done = match method {
        "GET" => store.layout(),
        "POST" => store.apply_layout(body).map(|_| "ok".to_string()),
        _ => return respond(s, "405 Method Not Allowed", "text/plain", b"GET or POST"),
    };
    drop(st);
    match done {
        Ok(text) => respond(s, "200 OK", "text/plain", text.as_bytes()),
        Err(e) if e.starts_with("the store") => {
            eprintln!("tf ui: the layout: {e}");
            respond(s, "500 Internal Server Error", "text/plain", e.as_bytes())
        }
        Err(e) => respond(s, "400 Bad Request", "text/plain", e.as_bytes()),
    }
}

/// The ids of a body: numbers divided by spaces or commas; None when a word is no number.
fn ids_of(body: &str) -> Option<Vec<u64>> {
    body.split(|c: char| c.is_whitespace() || c == ',')
        .filter(|w| !w.is_empty())
        .map(|w| w.parse::<u64>().ok())
        .collect()
}

/// How long the start of a session waits for a task no file has yet.
const FRESH: Duration = Duration::from_millis(2500);

/// `POST /session` (body: the ids of the tasks, in the order of the plan; the `Tf-Root` header is the
/// home folder the agent works in, `Tf-Run` the number of the agent when the server started it,
/// `Tf-Claude` the Claude Code session it runs in),
/// `POST /session/<session>/update` (body: `<task> <status>` or
/// `add <task>`), `POST /session/attach` (body: the ids of new tasks, `State::attach`), `POST /session/<session>/talk`
/// (body: the words of the owner, `State::talk`), `POST /session/<session>/continue` and `/restart` (`again`) and `DELETE /session/<session>`. The sessions go to the page inside the graph, so a
/// change of them is a `graph` event like any other. `page` says the request comes from the page
/// (it has an `Origin`), not from the cli: the page ends only a session that
/// `State::ends_from_the_page` allows.
fn session(
    s: &mut TcpStream,
    shared: &Arc<Shared>,
    method: &str,
    path: &str,
    body: &str,
    (root, run, claude, page): (Option<&Path>, Option<u64>, Option<&str>, bool),
) -> std::io::Result<()> {
    let parts: Vec<&str> = path.trim_start_matches('/').split('/').collect();
    // what is refused here says why in words of its own
    if let ("POST", ["session", session, "talk"]) = (method, parts.as_slice()) {
        let session = session.parse().unwrap_or(0);
        let said = match body.trim() {
            "" => Err("the message is empty".into()),
            words => closed(shared, session).and_then(|()| {
                let mut st = shared.state.lock().unwrap();
                st.talk(shared, session, words)?;
                st.render_and_tell(shared);
                Ok(())
            }),
        };
        return match said {
            Ok(()) => respond(s, "200 OK", "text/plain", b"ok"),
            Err(e) => respond(s, "409 Conflict", "text/plain", e.as_bytes()),
        };
    }
    if let ("POST", ["session", session, what @ ("continue" | "restart")]) =
        (method, parts.as_slice())
    {
        let session = session.parse().unwrap_or(0);
        let said = again(shared, session, what, body.trim());
        return match said {
            Ok(said) => respond(s, "200 OK", "text/plain", said.as_bytes()),
            Err(e) => respond(s, "409 Conflict", "text/plain", e.as_bytes()),
        };
    }
    // an agent that ends its session keeps what its plan promised, or says why not (`left <why>`); git may take a
    // while, so the state is not locked then
    if let ("DELETE", ["session", session], false, "") =
        (method, parts.as_slice(), page, body.trim())
    {
        let (places, current) = {
            let st = shared.state.lock().unwrap();
            let own = claude.and_then(|c| st.session_of(c));
            let id = session.parse().ok().or(own.filter(|_| *session == "-"));
            let id = id.filter(|id| st.meant(*id, claude).is_ok());
            id.map_or((Vec::new(), false), |id| st.promised(id))
        };
        let not = places.iter();
        let not = not.filter_map(|(name, p)| Some(format!("{name}: {}", unready(p, current)?)));
        let not: Vec<String> = not.collect();
        if !not.is_empty() {
            let why = format!(
                "the plan promised `Queue: yes`, and the next plan starts here: {}. Commit and merge the work and check out the default branch; when this is not of your work, `tf session end - --left \"<why>\"`",
                not.join("; ")
            );
            return respond(s, "409 Conflict", "text/plain", why.as_bytes());
        }
    }
    let result = {
        let mut st = shared.state.lock().unwrap();
        // `-` is the running session of the Claude Code session that speaks
        let own = claude.and_then(|c| st.session_of(c)).map(|s| s.to_string());
        let mut parts = parts;
        if let (Some(id @ &mut "-"), Some(own)) = (parts.get_mut(1), &own) {
            *id = own;
        }
        let of = |st: &State, g: u64| match page {
            true => Ok(g),
            false => st.meant(g, claude),
        };
        let r = match (method, parts.as_slice()) {
            (_, ["session", "-", ..]) => Err(No::Refused(NO_OWN_SESSION.into())),
            ("POST", ["session"]) => match ids_of(body) {
                Some(ids) => {
                    // a task written a moment ago is known with the next poll of the files
                    st = shared
                        .changed
                        .wait_timeout_while(st, FRESH, |st| !ids.iter().any(|i| st.known(*i)))
                        .unwrap()
                        .0;
                    let id = st.begin(&ids, root, run, claude);
                    id.map(|id| id.to_string())
                }
                None => Err(No::Bad("body is the ids of the plan")),
            },
            // a new task of a conversation whose session ended; the answer is empty for any other
            ("POST", ["session", "attach"]) => match (ids_of(body), claude) {
                (Some(ids), Some(claude)) => {
                    let session = st.attach(claude, &ids);
                    Ok(session.map_or(String::new(), |g| g.to_string()))
                }
                _ => Err(No::Bad(
                    "body is the ids of the new tasks of a Claude Code session",
                )),
            },
            ("POST", ["session", session, "update"]) => session
                .parse()
                .map_err(|_| No::Bad("bad session id"))
                .and_then(|g| of(&st, g))
                .and_then(|g| st.update(g, body))
                .map(|_| "ok".to_string()),
            ("POST", ["session", session, "step"]) => session
                .parse()
                .map_err(|_| No::Bad("bad session id"))
                .and_then(|g| of(&st, g))
                .and_then(|g| st.step(g, body))
                .map(|_| "ok".to_string()),
            ("POST", ["session", session, "finalize"]) => session
                .parse()
                .map_err(|_| No::Bad("bad session id"))
                .and_then(|g| of(&st, g))
                .and_then(|g| st.finalize(g))
                .map(|_| "ok".to_string()),
            ("DELETE", ["session", session]) => session
                .parse()
                .map_err(|_| No::Bad("bad session id"))
                .and_then(|g| of(&st, g))
                .and_then(|g| {
                    let done = match page && !st.ends_from_the_page(g) {
                        true => Err(PAGE_ENDS),
                        false if page => st.end_from_the_page(g),
                        false => st.end(g),
                    };
                    done.map_err(No::Bad)
                })
                .map(|_| "ok".to_string()),
            _ => Err(No::Bad("not found")),
        };
        if r.is_ok() {
            st.render_and_tell(shared);
        }
        r
    };
    match result {
        Ok(text) => respond(s, "200 OK", "text/plain", text.as_bytes()),
        Err(No::Bad("not found")) => respond(s, "404 Not Found", "text/plain", b"not found"),
        Err(No::Bad("no such session")) => {
            respond(s, "404 Not Found", "text/plain", NO_SESSION.as_bytes())
        }
        Err(No::Refused(why)) => respond(s, "409 Conflict", "text/plain", why.as_bytes()),
        Err(No::Bad(PAGE_ENDS)) => respond(s, "409 Conflict", "text/plain", PAGE_ENDS.as_bytes()),
        Err(No::Bad(e)) => respond(s, "400 Bad Request", "text/plain", e.as_bytes()),
    }
}

/// `POST /session/<session>/continue` and `/restart` (body: the id of a model, or nothing): the work of a
/// session whose agent failed goes on (`State::go_on`), or begins again (`State::restart`).
fn again(shared: &Arc<Shared>, session: u64, what: &str, model: &str) -> Result<String, String> {
    let model = models::asked(model)?;
    let id = shared.state.lock().unwrap().failed_of(session)?.id;
    let on = what == "continue";
    if on {
        closed(shared, id)?;
    }
    let mut st = shared.state.lock().unwrap();
    let said = match on {
        true => st.go_on(shared, id),
        false => st.restart(shared, id, model),
    };
    st.render_and_tell(shared);
    said
}

/// What a session command gets for a number that no running session has.
const NO_SESSION: &str =
    "no session with this number runs: an agent names its own with `-`, never by a task";

/// What a session command with the session `-` gets when its Claude Code session has none that runs.
const NO_OWN_SESSION: &str =
    "this conversation has no running session: `tf session start <task_id>...` starts one";

/// What a plan command with the session `-` gets when its Claude Code session has no session here.
const NO_OWN_PLAN: &str = "the ui has no plan of this session: a restart of the ui loses the plans, propose it again with `tf plan add`";

/// `/plan/<session>/...` and `/changes`: what an agent proposes in plan mode and what the owner
/// makes of it on the page (`plan`), the approval of the plan included. Nothing here touches a `tf.md`.
fn plan_request(
    s: &mut TcpStream,
    shared: &Arc<Shared>,
    method: &str,
    path: &str,
    query: &str,
    body: &str,
    (root, claude, page): (Option<&Path>, Option<&str>, bool),
) -> std::io::Result<()> {
    let mut parts: Vec<&str> = path.trim_start_matches('/').split('/').collect();
    // the start of a saved plan says why it is refused in words of its own
    if let ("POST", ["plan", session, "implement"]) = (method, parts.as_slice()) {
        // the model, and whether it goes on in the conversation (`Way`): each may be left out
        let (model, way) = Way::read(body);
        let model = match models::asked(&model) {
            Ok(model) => model,
            Err(e) => return respond(s, "400 Bad Request", "text/plain", e.as_bytes()),
        };
        let session = session.parse().unwrap_or(0);
        let on = way == Some(Way::On);
        let free = if on { closed(shared, session) } else { Ok(()) };
        let mut st = shared.state.lock().unwrap();
        let said = free.and_then(|()| st.implement(shared, session, on, model));
        st.render_and_tell(shared);
        return match said {
            Ok(said) => respond(s, "200 OK", "text/plain", said.as_bytes()),
            Err(e) => respond(s, "409 Conflict", "text/plain", e.as_bytes()),
        };
    }
    // the ids of the tasks; for a saved plan a second line has the model and the way, as `implement` does
    if let ("POST", ["plan", session, "include"]) = (method, parts.as_slice()) {
        let (ids, how) = body.split_once('\n').unwrap_or((body, ""));
        let (model, way) = Way::read(how);
        let asked = models::asked(&model).and_then(|m| Ok((ids_of(ids).ok_or(NO_TASK)?, m)));
        let (ids, model) = match asked {
            Ok(asked) => asked,
            Err(e) => return respond(s, "400 Bad Request", "text/plain", e.as_bytes()),
        };
        let session = session.parse().unwrap_or(0);
        let on = way == Some(Way::On);
        let free = if on { closed(shared, session) } else { Ok(()) };
        let mut st = shared.state.lock().unwrap();
        let said = free.and_then(|()| st.include(shared, session, &ids, on, model));
        st.render_and_tell(shared);
        // a hook that waits is woken by it, also when the picture is the same
        shared.changed.notify_all();
        return match said {
            Ok(said) => respond(s, "200 OK", "text/plain", said.as_bytes()),
            Err(e) => respond(s, "409 Conflict", "text/plain", e.trim().as_bytes()),
        };
    }
    if let ("POST", ["plan", session, what @ ("enqueue" | "dequeue" | "move")]) =
        (method, parts.as_slice())
    {
        let session = session.parse().unwrap_or(0);
        // `before <session>` or `after <session>`: a neighbour, for the queue may have moved on meanwhile
        let by = match body.trim().split_once(' ') {
            Some((way @ ("before" | "after"), id)) => {
                id.parse().ok().map(|id| (id, way == "after"))
            }
            _ => None,
        };
        if *what == "move" && by.is_none() {
            let why = b"before <session> or after <session>";
            return respond(s, "400 Bad Request", "text/plain", why);
        }
        let mut st = shared.state.lock().unwrap();
        st.refresh();
        let said = match *what {
            "enqueue" => {
                let (model, way) = Way::read(body);
                let model = models::asked(&model);
                model.and_then(|m| st.queue_up(session, m, way == Some(Way::On)))
            }
            _ => match by.filter(|_| *what == "move") {
                Some((by, after)) => st.move_queued(session, by, after),
                None => st.leave_queue(session),
            },
        };
        st.render_and_tell(shared);
        return match said {
            Ok(()) => respond(s, "200 OK", "text/plain", b"ok"),
            Err(e) => respond(s, "409 Conflict", "text/plain", e.as_bytes()),
        };
    }
    let result: Result<String, &'static str> = {
        let mut st = shared.state.lock().unwrap();
        // `-` is the session of the Claude Code session that speaks, which may be bare
        // (an agent that proposes plans, whether its hooks said so or not)
        let own = claude.and_then(|c| {
            let says = method == "POST" && matches!(parts.get(2), Some(&("add" | "prepare")));
            let has = st.session_of(c);
            has.or_else(|| Some(st.plans_now(c, root.filter(|_| says)?)))
        });
        let own = own.map(|g| g.to_string());
        if let (Some(session @ &mut "-"), Some(own)) = (parts.get_mut(1), &own) {
            *session = own;
        }
        let meant = parts.get(1).and_then(|g| g.parse().ok());
        let meant = match meant.filter(|_| !page).map(|g| st.meant(g, claude)) {
            Some(Err(No::Refused(why))) => {
                drop(st);
                return respond(s, "409 Conflict", "text/plain", why.as_bytes());
            }
            of => of.and_then(Result::ok).map(|g| g.to_string()),
        };
        if let (Some(session), Some(meant)) = (parts.get_mut(1), &meant) {
            *session = meant;
        }
        let key_text = |b: &str| -> Result<(String, String), &'static str> {
            let (k, t) = b
                .trim()
                .split_once(char::is_whitespace)
                .unwrap_or((b.trim(), ""));
            Ok((k.to_string(), t.trim().to_string()))
        };
        let r = match (method, parts.as_slice()) {
            ("GET", ["changes"]) => {
                let since = query
                    .split('&')
                    .find_map(|p| p.strip_prefix("since="))
                    .and_then(|n| n.parse().ok())
                    .unwrap_or(0);
                match root {
                    Some(root) => Ok(st.plan_changes(root, since)),
                    None => Err("no project"),
                }
            }
            (_, ["plan", "-", ..]) => Err(NO_OWN_PLAN),
            ("GET", ["plan", session]) => {
                session
                    .parse::<u64>()
                    .map_err(|_| "bad session id")
                    .and_then(|g| {
                        // its tasks first: a question that names none is about all of them
                        let tasks = st.running(g)?.tasks.iter().map(|t| t.0.to_string());
                        let tasks = tasks.collect::<Vec<_>>().join(" ");
                        let of = st.plans.iter().find(|(x, _)| *x == g);
                        let plan = of.map(|(_, p)| p.encode()).unwrap_or_default();
                        Ok(format!("s\t{tasks}\n{plan}"))
                    })
            }
            ("DELETE", ["plan", session]) => session
                .parse::<u64>()
                .map_err(|_| "bad session id")
                .and_then(|g| st.running(g).map(|_| g))
                .map(|g| {
                    st.plans.retain(|(x, _)| *x != g);
                    "ok".to_string()
                }),
            ("POST", ["plan", session, "committed"]) => session
                .parse::<u64>()
                .map_err(|_| "bad session id")
                .map(|g| {
                    st.plan_committed(g, root, body);
                    "ok".to_string()
                }),
            ("GET", ["plan", session, "guess"]) => match session.parse::<u64>() {
                Ok(g) => {
                    let mine = |x: &Groom| {
                        x.session == Some(g) && x.runs.iter().any(|r| r == groom::MODELS)
                    };
                    let runs = |st: &mut State| st.grooms.iter().any(mine);
                    let wait = shared.changed.wait_timeout_while(st, GUESS_WAIT, runs);
                    st = wait.unwrap().0;
                    Ok(st.guess_text(g))
                }
                Err(_) => Err("bad session id"),
            },
            ("GET", ["plan", session, "groomed"]) => match session.parse::<u64>() {
                Ok(g) => {
                    let runs = |st: &mut State| {
                        let mut all = st.drafts.iter();
                        all.any(|d| d.session == g && d.said.is_none())
                    };
                    let wait = shared.changed.wait_timeout_while(st, GROOMED_WAIT, runs);
                    st = wait.unwrap().0;
                    Ok(st.groomed_text(g))
                }
                Err(_) => Err("bad session id"),
            },
            ("GET", ["plan", session, "saved"]) => session
                .parse::<u64>()
                .map_err(|_| "bad session id")
                .and_then(|g| st.saved_text(g)),
            ("POST", ["plan", session, "saved"]) => session
                .parse::<u64>()
                .map_err(|_| "bad session id")
                .and_then(|g| {
                    st.save_plan(shared, g, root, body)?;
                    Ok("ok".to_string())
                }),
            ("POST", ["plan", session, what @ ("discard" | "again")]) => session
                .parse::<u64>()
                .map_err(|_| "bad session id")
                .and_then(|g| Ok((g, st.drop_saved(g)?)))
                .map(|(g, ids)| match *what {
                    "again" => st
                        .dispatch(shared, &ids, false, models::DEFAULT)
                        .unwrap_or_else(|e| e),
                    _ => {
                        st.free(g);
                        "ok".to_string()
                    }
                }),
            (
                "POST",
                ["plan", session, what @ ("start" | "queue" | "save" | "keep" | "terminal")],
            ) => {
                session
                    .parse::<u64>()
                    .map_err(|_| "bad session id")
                    .and_then(|g| st.replied(g, what, body))
                    .map(|_| {
                        // the hook that waits is woken by it, also when the picture is the same
                        shared.changed.notify_all();
                        "ok".to_string()
                    })
            }
            ("POST", ["plan", session, what]) => session
                .parse::<u64>()
                .map_err(|_| "bad session id")
                .and_then(|g| {
                    if *what == "answer" {
                        let (k, t) = key_text(body)?;
                        let said = st.answered(g, k, t);
                        // a plan that goes back wakes its hook, also when the picture is the same
                        shared.changed.notify_all();
                        return said;
                    }
                    let ev = match *what {
                        "add" => plan::parse_add(body)?,
                        "prepare" => {
                            let d = plan::parse_prepare(body)?;
                            if !st.is_draft(d.id) {
                                return Err("only a draft is prepared");
                            }
                            plan::Event::Prepare(d)
                        }
                        "edit" => {
                            let (k, t) = key_text(body)?;
                            plan::Event::Edit(k, t)
                        }
                        "decline" => plan::Event::Decline(body.trim().to_string()),
                        "restore" => plan::Event::Restore(body.trim().to_string()),
                        _ => return Err("not found"),
                    };
                    st.plan_event(g, ev)
                }),
            _ => Err("not found"),
        };
        if r.is_ok() && method != "GET" {
            st.render_and_tell(shared);
        }
        r
    };
    match result {
        Ok(text) => respond(s, "200 OK", "text/plain", text.as_bytes()),
        Err("not found" | "no such session") => {
            respond(s, "404 Not Found", "text/plain", b"not found")
        }
        Err(NO_OWN_PLAN) => respond(s, "404 Not Found", "text/plain", NO_OWN_PLAN.as_bytes()),
        Err(e) => respond(s, "400 Bad Request", "text/plain", e.as_bytes()),
    }
}

/// A hook goes back to the terminal when no page was open for this long: a page that is loaded
/// again is away for a moment.
const NO_PAGE: Duration = Duration::from_secs(5);

/// `POST /hook` (body: the event of a hook of Claude Code, the `Tf-Claude` and `Tf-Root` headers
/// say of which session). A question and a plan are held until the owner answers them on the page:
/// the reply is what `hook::Reply` encodes. The terminal asks when no page is open, after
/// `hook::WAIT` seconds, and when the owner says so on the page. A hook that is gone (the owner
/// stopped it in the terminal) takes its questions with it.
///
/// `POST /host` is the same for an agent the server started (`tf host`): it has no terminal, so its
/// question and its plan wait with no limit and with no page open (`patient`).
fn hook_request(
    s: &mut TcpStream,
    shared: &Shared,
    body: &str,
    (root, claude): (Option<&Path>, Option<&str>),
    patient: bool,
) -> std::io::Result<()> {
    let event = serde_json::from_str(body)
        .ok()
        .and_then(|v| Event::read(&v));
    let (Some(event), Some(root), Some(claude)) = (event, root, claude) else {
        return respond(s, "400 Bad Request", "text/plain", b"not a hook");
    };
    let mut st = shared.state.lock().unwrap();
    let wait = st.hooked(claude, root, event);
    st.render_and_tell(shared);
    let Some(n) = wait else {
        return respond(
            s,
            "200 OK",
            "text/plain",
            Reply::Terminal.encode().as_bytes(),
        );
    };
    let until = Instant::now() + Duration::from_secs(hook::WAIT);
    let open = || shared.pages.load(Ordering::SeqCst) > 0;
    let mut seen = open().then(Instant::now);
    let mut gone = false;
    let reply = loop {
        if let Some(reply) = st.settled(claude, n) {
            break reply;
        }
        let left = until.saturating_duration_since(Instant::now());
        if open() {
            seen = Some(Instant::now());
        }
        let late = left.is_zero() || seen.is_none_or(|at| at.elapsed() >= NO_PAGE);
        if gone || (late && !patient) {
            break Reply::Terminal;
        }
        st = shared
            .changed
            .wait_timeout_while(st, SLICE, |st| st.settled(claude, n).is_none())
            .unwrap()
            .0;
        gone = hung_up(s);
    };
    st.waited(claude, n, gone);
    st.render_and_tell(shared);
    drop(st);
    if gone {
        return Ok(());
    }
    respond(s, "200 OK", "text/plain", reply.encode().as_bytes())
}

/// How long an agent has to end when the owner takes its session over, before it is killed, and the
/// longest time `POST /resume` takes.
const TERM_WAIT: Duration = Duration::from_secs(10);
pub const HAND_OVER: Duration = Duration::from_secs(15);

/// Ends the process group `group` with the signal `signal`.
pub(crate) fn signal_group(signal: &str, group: u32) {
    let mut kill = Command::new("kill");
    let _ = kill.args([signal, "--", &format!("-{group}")]).status();
}

/// `POST /resume` (body: a Claude Code session): the owner opens the session in a terminal (`tf
/// resume`). An agent of the server that runs on it is ended, and the answer (`Handed`) comes when
/// its process is gone: a session is never open twice.
fn resume(s: &mut TcpStream, shared: &Shared, method: &str, claude: &str) -> std::io::Result<()> {
    if method != "POST" {
        return respond(s, "405 Method Not Allowed", "text/plain", b"POST only");
    }
    let mut st = shared.state.lock().unwrap();
    if st.last_of(claude).is_some_and(|x| x.talk.answers()) {
        let why = b"its agent answers a message of the page now: wait for the answer";
        return respond(s, "409 Conflict", "text/plain", why);
    }
    let run = st.last_of(claude).and_then(|x| x.run);
    if let Some(n) = run.filter(|n| st.take_over(*n)) {
        let group = st.procs.get(&n).copied();
        for (signal, wait) in [("-TERM", TERM_WAIT), ("-KILL", HAND_OVER - TERM_WAIT)] {
            let runs = |st: &State| st.runs.iter().any(|r| r.n == n && r.state.runs());
            if !runs(&st) {
                break;
            }
            group.into_iter().for_each(|g| signal_group(signal, g));
            let until = Instant::now() + wait;
            while runs(&st) && Instant::now() < until {
                st = shared.changed.wait_timeout(st, WATCH).unwrap().0;
            }
        }
        if st.runs.iter().any(|r| r.n == n && r.state.runs()) {
            let why = b"the agent the ui runs on this session does not end";
            return respond(s, "409 Conflict", "text/plain", why);
        }
    }
    let handed = st.handed(claude);
    drop(st);
    match handed {
        Some(h) => respond(s, "200 OK", "text/plain", h.encode().as_bytes()),
        None => respond(s, "404 Not Found", "text/plain", b"no such session"),
    }
}

/// `POST /pick` (body: the ids the page has picked, empty for none) and `GET /pick` (the ids, one
/// per line: with a `Tf-Root` header only the picks that live in that home folder). The ids no
/// file has are skipped.
fn pick(
    s: &mut TcpStream,
    shared: &Shared,
    method: &str,
    body: &str,
    root: Option<&Path>,
) -> std::io::Result<()> {
    let mut st = shared.state.lock().unwrap();
    match method {
        "POST" => match ids_of(body) {
            Some(ids) => {
                st.picked = ids.into_iter().filter(|&id| st.known(id)).collect();
                respond(s, "200 OK", "text/plain", b"ok")
            }
            None => respond(
                s,
                "400 Bad Request",
                "text/plain",
                b"body is the picked ids",
            ),
        },
        "GET" => {
            let mine = |id: &&u64| root.is_none() || st.owner(**id) == root;
            let text: String = st
                .picked
                .iter()
                .filter(mine)
                .map(|id| format!("{id}\n"))
                .collect();
            respond(s, "200 OK", "text/plain", text.as_bytes())
        }
        _ => respond(s, "405 Method Not Allowed", "text/plain", b"GET or POST"),
    }
}

/// Whether the conversation of the session `session` may go on in the background: Claude Code says who has
/// it open, for the server cannot know. An error says that a terminal has. The
/// state is not locked while Claude Code answers.
fn closed(shared: &Shared, session: u64) -> Result<(), String> {
    let st = shared.state.lock().unwrap();
    let s = st.sessions.iter().find(|s| s.id == session);
    let Some((s, claude)) = s.and_then(|s| Some((s, s.claude.clone()?))) else {
        return Ok(());
    };
    // any other answer needs no question, or is an error of its own
    if st.takes(s).is_err() {
        return Ok(());
    }
    let path = st.starter.path.clone();
    drop(st);
    match resume::is_open(&claude, path.as_deref()) {
        true => Err("its conversation is open in a terminal: close it there first".into()),
        false => Ok(()),
    }
}

/// How often a waiting request looks whether its agent is still there.
const SLICE: Duration = Duration::from_secs(1);

/// Whether the other side of the connection is gone.
fn hung_up(s: &TcpStream) -> bool {
    if s.set_nonblocking(true).is_err() {
        return true;
    }
    let gone = match s.peek(&mut [0u8; 1]) {
        Ok(0) => true,
        Ok(_) => false,
        Err(e) => e.kind() != std::io::ErrorKind::WouldBlock,
    };
    s.set_nonblocking(false).is_err() || gone
}

/// `POST /play[?model=<id>][&on]` (body: the ids of one click on the play button): the server starts an agent on
/// them, in a new session in each project. `on`: it goes on in the session that has them and in the conversation of that
/// session. The answer says what was done, a line for each project. The ids no
/// file has are skipped, and so are the tasks no play takes (`NoPlay`): the answer names each with its reason,
/// and it is `409` when none is left.
fn play(
    s: &mut TcpStream,
    shared: &Arc<Shared>,
    method: &str,
    query: &str,
    body: &str,
) -> std::io::Result<()> {
    if method != "POST" {
        return respond(s, "405 Method Not Allowed", "text/plain", b"POST only");
    }
    let Some(ids) = ids_of(body) else {
        let text = b"body is the played ids";
        return respond(s, "400 Bad Request", "text/plain", text);
    };
    let model = query.split('&').find_map(|p| p.strip_prefix("model="));
    let model = match models::asked(model.unwrap_or("")) {
        Ok(model) => model,
        Err(e) => return respond(s, "400 Bad Request", "text/plain", e.as_bytes()),
    };
    let on = query.split('&').any(|p| p == "on");
    let st = shared.state.lock().unwrap();
    let goals = ids.iter().filter_map(|id| attached(*id, &st.sessions));
    let goals: BTreeSet<u64> = goals.filter(|_| on).map(|s| s.id).collect();
    drop(st);
    let free = goals.into_iter().try_for_each(|g| closed(shared, g));
    let mut st = shared.state.lock().unwrap();
    let said = free.and_then(|()| st.dispatch(shared, &ids, on, model));
    st.render_and_tell(shared);
    match said {
        Ok(said) => respond(s, "200 OK", "text/plain", said.as_bytes()),
        Err(e) if e == NO_TASK => respond(s, "400 Bad Request", "text/plain", e.as_bytes()),
        Err(e) => respond(s, "409 Conflict", "text/plain", e.as_bytes()),
    }
}

/// `POST /view` (what the native window shows, kept while it is connected) and `GET /view`, which a page of the
/// browser asks for when `tf ui --web` opened it beside the window.
fn view(s: &mut TcpStream, shared: &Shared, method: &str, body: &str) -> std::io::Result<()> {
    let mut view = shared.view.lock().unwrap();
    let (status, text) = match method {
        "POST" if shared.windows.load(Ordering::SeqCst) == 0 => ("409 Conflict", "no window"),
        "POST" => {
            *view = body.to_string();
            ("200 OK", "ok")
        }
        "GET" if view.is_empty() => ("404 Not Found", "no window"),
        "GET" => ("200 OK", view.as_str()),
        _ => ("405 Method Not Allowed", "GET or POST"),
    };
    respond(s, status, "text/plain", text.as_bytes())
}

/// `POST /stop`: ends this process. While something still works (`State::work`) the answer is what, with 409,
/// unless the body is `yes`. The pages hear of it first, so that they do not take it for a lost connection.
fn stop_request(
    s: &mut TcpStream,
    shared: &Shared,
    method: &str,
    body: &str,
) -> std::io::Result<()> {
    if method != "POST" {
        return respond(s, "405 Method Not Allowed", "text/plain", b"POST only");
    }
    let work = shared.state.lock().unwrap().work();
    if !work.is_empty() && body.trim() != "yes" {
        return respond(s, "409 Conflict", "text/plain", work.as_bytes());
    }
    let home = {
        // under the lock, so that no stream misses it
        let st = shared.state.lock().unwrap();
        shared.stopping.store(true, Ordering::SeqCst);
        shared.changed.notify_all();
        st.home.clone()
    };
    if let Some(home) = home {
        let _ = std::fs::remove_file(record(&home));
    }
    let _ = respond(s, "200 OK", "text/plain", b"ok");
    let _ = s.shutdown(std::net::Shutdown::Write);
    thread::sleep(Duration::from_millis(300));
    // nobody writes to the store while the state is held
    let _st = shared.state.lock().unwrap();
    std::process::exit(0);
}

/// `GET /ping`: says that this is a tf ui, its version, its pid, how many pages are connected,
/// and how long ago the browser was opened for it (`opened=` in seconds, nothing when never).
fn ping_text(shared: &Shared) -> String {
    let opened = match shared.opened.load(Ordering::SeqCst) {
        0 => String::new(),
        at => now().saturating_sub(at).to_string(),
    };
    format!(
        "tf ui\nversion={}\npid={}\npages={}\nnative={}\nopened={opened}\n",
        version::text(),
        std::process::id(),
        shared.pages.load(Ordering::SeqCst),
        shared.windows.load(Ordering::SeqCst)
    )
}

/// Whether `host` (`name:port`) is this server: only `127.0.0.1` and `localhost` on its port.
fn own_host(host: &str, port: u16) -> bool {
    host == format!("127.0.0.1:{port}") || host == format!("localhost:{port}")
}

/// Refuses a request. Its body, of `length` bytes, is read first and dropped: a socket that is closed
/// with data nobody read resets the connection, and the client may never see the answer. No more is
/// read than the server takes of any request.
fn refuse(
    s: &mut TcpStream,
    reader: impl Read,
    length: usize,
    status: &str,
    why: &[u8],
) -> std::io::Result<()> {
    let most = length.min(MAX_LAYOUT) as u64;
    std::io::copy(&mut reader.take(most), &mut std::io::sink())?;
    respond(s, status, "text/plain", why)
}

fn handle(mut s: TcpStream, shared: &Arc<Shared>) -> std::io::Result<()> {
    let mut reader = BufReader::new(s.try_clone()?);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    // of the headers: the length of the body, who asks (the host and the origin of a browser),
    // the home folder of the agent and the number of an agent the server started
    let mut length = 0;
    let mut root: Option<PathBuf> = None;
    let mut run: Option<u64> = None;
    let mut claude: Option<String> = None;
    let (mut host, mut origin) = (String::new(), None);
    loop {
        let mut h = String::new();
        if reader.read_line(&mut h)? == 0 || h.trim().is_empty() {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            let v = v.trim();
            if k.eq_ignore_ascii_case("content-length") {
                length = v.parse().unwrap_or(0);
            } else if k.eq_ignore_ascii_case("tf-root") && !v.is_empty() {
                root = Some(PathBuf::from(v));
            } else if k.eq_ignore_ascii_case("tf-run") {
                run = v.parse().ok();
            } else if k.eq_ignore_ascii_case("tf-claude") {
                claude = Some(v.to_string()).filter(|v| is_session_id(v));
            } else if k.eq_ignore_ascii_case("host") {
                host = v.to_string();
            } else if k.eq_ignore_ascii_case("origin") {
                origin = Some(v.to_string());
            }
        }
    }
    let root = root.as_deref();
    let mut parts = line.split_whitespace();
    let (method, target) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    // The server starts agents: no page of another site may talk to it. A request names this
    // server as its host (a name that only resolves here does not), and a request that changes
    // something and comes from a page comes from the page of this server.
    let foreign = |o: &String| {
        !o.strip_prefix("http://")
            .is_some_and(|h| own_host(h, shared.port))
    };
    if !own_host(&host, shared.port) || (method != "GET" && origin.as_ref().is_some_and(foreign)) {
        let why = b"not for this server";
        return refuse(&mut s, reader, length, "403 Forbidden", why);
    }
    if let Some(n) = run {
        let mut st = shared.state.lock().unwrap();
        if st.heard(n) {
            st.render_and_tell(shared);
        }
    }
    let path = target.split('?').next().unwrap_or("");
    let query = target.split_once('?').map_or("", |(_, q)| q);
    if let Some(session) = log_of(path).filter(|_| method == "GET") {
        let log = shared.state.lock().unwrap().log_json(session);
        return match log {
            Ok(json) => respond(&mut s, "200 OK", "application/json", json.as_bytes()),
            Err(e) => respond(&mut s, "404 Not Found", "text/plain", e.as_bytes()),
        };
    }
    let posts = [
        "/play", "/groom", "/pick", "/session", "/opened", "/layout", "/hook", "/host", "/resume",
        "/update", "/new", "/propose", "/drafts", "/config", "/seed", "/stop", "/view",
    ];
    if posts.contains(&path)
        || path.starts_with("/session/")
        || path.starts_with("/plan/")
        || path == "/grooming"
        || path.starts_with("/grooming/")
        || path.starts_with("/task/")
        || path.starts_with("/update/")
        || path.starts_with("/account/")
        || path.starts_with("/drafts/")
        || path.starts_with("/seed/")
        || path == "/changes"
    {
        // a hook carries the text of a plan
        let most = match path {
            "/layout" | "/hook" | "/host" => MAX_LAYOUT,
            "/new" | "/drafts" => MAX_NEW,
            _ => MAX_BODY,
        };
        if length > most {
            return respond(&mut s, "413 Payload Too Large", "text/plain", b"too large");
        }
        let mut bytes = vec![0; length];
        reader.read_exact(&mut bytes)?;
        // the images of a new task are no text
        let raw = path == "/new" || path == "/drafts";
        let text = if raw { &[][..] } else { &bytes };
        let body = String::from_utf8_lossy(text);
        return match path {
            "/play" => play(&mut s, shared, method, query, &body),
            "/groom" => {
                // the page tells which tasks the owner is about to have planned
                let ids = ids_of(&body).filter(|_| method == "POST");
                let Some(ids) = ids else {
                    return respond(&mut s, "400 Bad Request", "text/plain", b"body is the ids");
                };
                let mut st = shared.state.lock().unwrap();
                st.groom(shared, &ids);
                st.render_and_tell(shared);
                drop(st);
                respond(&mut s, "200 OK", "text/plain", b"ok")
            }
            p if p == "/grooming" || p.starts_with("/grooming/") => {
                grooming_request(&mut s, shared, method, (path, query), &body)
            }
            p if p.starts_with("/task/") => {
                let said = match method {
                    "POST" => edit_task(shared, p, &body),
                    _ => Err("POST only".into()),
                };
                match said {
                    Ok(text) => respond(&mut s, "200 OK", "text/plain", text.as_bytes()),
                    Err(e) => respond(&mut s, "409 Conflict", "text/plain", e.as_bytes()),
                }
            }
            "/resume" => resume(&mut s, shared, method, body.trim()),
            "/new" => {
                let said = match method {
                    "POST" => new_task(shared, &bytes),
                    _ => Err("POST only".into()),
                };
                match said {
                    Ok(text) => respond(&mut s, "200 OK", "text/plain", text.as_bytes()),
                    Err(e) => respond(&mut s, "409 Conflict", "text/plain", e.as_bytes()),
                }
            }
            p if p == "/drafts" || p.starts_with("/drafts/") => {
                drafts(&mut s, shared, method, p, &bytes)
            }
            "/propose" => {
                let said = match method {
                    "POST" => propose(shared, &body),
                    _ => Err("POST only".into()),
                };
                match said {
                    Ok(json) => respond(&mut s, "200 OK", "application/json", json.as_bytes()),
                    Err(e) => respond(&mut s, "409 Conflict", "text/plain", e.as_bytes()),
                }
            }
            "/config" => {
                let said = match method {
                    "GET" => configure(shared, &queried(query, "root"), &[]),
                    "POST" => settings_of(&body).and_then(|(root, set)| match set.is_empty() {
                        true => Err("no setting to write".into()),
                        false => configure(shared, &root, &set),
                    }),
                    _ => Err("GET or POST only".into()),
                };
                match said {
                    Ok(json) => respond(&mut s, "200 OK", "application/json", json.as_bytes()),
                    Err(e) => respond(&mut s, "409 Conflict", "text/plain", e.as_bytes()),
                }
            }
            p if p == "/seed" || p.starts_with("/seed/") => {
                let said = match (method, p) {
                    ("GET", _) => seed_asked(shared, p, query),
                    ("POST", "/seed") => seed_place(shared, &body),
                    _ => Err("GET, or POST /seed".into()),
                };
                match said {
                    Ok(json) => respond(&mut s, "200 OK", "application/json", json.as_bytes()),
                    Err(e) => respond(&mut s, "409 Conflict", "text/plain", e.as_bytes()),
                }
            }
            "/pick" => pick(&mut s, shared, method, &body, root),
            p if p.starts_with("/account/") => {
                let what = p.strip_prefix("/account/").unwrap_or_default();
                let done = match method {
                    "POST" => account::clicked(shared, what, &body),
                    _ => Err("not found".into()),
                };
                match done {
                    Ok(()) => respond(&mut s, "200 OK", "text/plain", b"ok"),
                    Err(e) if e == "not found" => {
                        respond(&mut s, "404 Not Found", "text/plain", b"not found")
                    }
                    Err(e) => respond(&mut s, "409 Conflict", "text/plain", e.as_bytes()),
                }
            }
            p if p == "/update" || p.starts_with("/update/") => {
                let what = p.strip_prefix("/update/").unwrap_or("update");
                let done = match method {
                    "POST" => ui_update::clicked(shared, what),
                    _ => Err("not found"),
                };
                let (status, text) = match done {
                    Ok(()) => ("200 OK", "ok"),
                    Err("not found") => ("404 Not Found", "not found"),
                    Err(e) => ("409 Conflict", e),
                };
                respond(&mut s, status, "text/plain", text.as_bytes())
            }
            "/layout" => layout(&mut s, shared, method, &body),
            p if p.starts_with("/plan/") || p == "/changes" => {
                let who = (root, claude.as_deref(), origin.is_some());
                plan_request(&mut s, shared, method, path, query, &body, who)
            }
            "/hook" | "/host" => {
                let who = (root, claude.as_deref());
                hook_request(&mut s, shared, &body, who, path == "/host")
            }
            "/view" => view(&mut s, shared, method, &body),
            "/stop" => stop_request(&mut s, shared, method, &body),
            "/opened" => {
                shared.opened.store(now(), Ordering::SeqCst);
                respond(&mut s, "200 OK", "text/plain", b"ok")
            }
            _ => session(
                &mut s,
                shared,
                method,
                path,
                &body,
                (root, run, claude.as_deref(), origin.is_some()),
            ),
        };
    }
    if method != "GET" {
        let why = b"GET only";
        return refuse(&mut s, reader, length, "405 Method Not Allowed", why);
    }
    if let Some((id, file, ctype)) = image_of(path) {
        let root = shared.state.lock().unwrap().owner(id).map(PathBuf::from);
        let image = root.and_then(|r| std::fs::read(images::path(&r, file)).ok());
        return match image {
            Some(bytes) => respond(&mut s, "200 OK", ctype, &bytes),
            None => respond(&mut s, "404 Not Found", "text/plain", b"no such image"),
        };
    }
    match path {
        "/" | "/index.html" => respond(
            &mut s,
            "200 OK",
            "text/html; charset=utf-8",
            ui_assets::INDEX_HTML,
        ),
        "/tf_ui.js" => respond(&mut s, "200 OK", "text/javascript", ui_assets::JS),
        "/tf_ui_bg.wasm" => respond(&mut s, "200 OK", "application/wasm", ui_assets::WASM),
        "/ping" => respond(&mut s, "200 OK", "text/plain", ping_text(shared).as_bytes()),
        "/work" => {
            let work = shared.state.lock().unwrap().work();
            respond(&mut s, "200 OK", "text/plain", work.as_bytes())
        }
        "/graph" => {
            let all = query.split('&').any(|p| p == "all=1");
            let st = shared.state.lock().unwrap();
            let json = if all { st.all.clone() } else { st.open.clone() };
            drop(st);
            respond(&mut s, "200 OK", "application/json", json.as_bytes())
        }
        "/events" => events(&mut s, shared, query.split('&').any(|p| p == "native=1")),
        _ => respond(&mut s, "404 Not Found", "text/plain", b"not found"),
    }
}

/// The task, the file and the content type of `/image/<task>/<file>`.
fn image_of(path: &str) -> Option<(u64, &str, &'static str)> {
    let (id, file) = path.strip_prefix("/image/")?.split_once('/')?;
    Some((id.parse().ok()?, file, images::content_type(file)?))
}

/// The session of `/session/<session>/log`.
fn log_of(path: &str) -> Option<u64> {
    let session = path.strip_prefix("/session/")?.strip_suffix("/log")?;
    session.parse().ok()
}

/// Reads what was added to the transcripts of the sessions and keeps it, every `poll`. A thread of
/// its own: the first reading of a long conversation takes a while, and holds nobody up.
fn follow_logs(shared: &Shared, home: &Path, poll: Duration) {
    let mut reader = transcript::Reader::new(home);
    loop {
        let logged = shared.state.lock().unwrap().logged();
        let mut there = BTreeSet::new();
        for (claude, last) in logged {
            let said = reader.read(&claude, last);
            if reader.has(&claude) {
                there.insert(claude.clone());
            }
            if !said.0.is_empty() || !said.1.is_empty() {
                let mut st = shared.state.lock().unwrap();
                st.keep_log(&claude, &said);
                st.render_and_tell(shared);
            }
        }
        let mut st = shared.state.lock().unwrap();
        if st.transcripts != there {
            st.transcripts = there;
            st.render_and_tell(shared);
        }
        st.passes += 1;
        if !st.calls.is_empty() {
            shared.changed.notify_all();
        }
        drop(st);
        thread::sleep(poll);
    }
}

/// Starts the poller and the accept loop on `listener`; `source` reads the current sources.
/// Returns once both threads run; the threads live as long as the process. The sessions are kept
/// in `store`; with none, or with one that cannot be read, in memory only.
fn serve<F>(
    listener: TcpListener,
    mut source: F,
    poll: Duration,
    home: Option<PathBuf>,
    starter: Starter,
    store: Option<Store>,
) -> Result<(), String>
where
    F: FnMut() -> Result<Vec<Source>, String> + Send + 'static,
{
    let first = source()?;
    let mut said = shared_ids(&first);
    said.iter().for_each(|l| eprintln!("{l}"));
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let home_of_logs = home.clone().filter(|_| store.is_some());
    let mut state = State::new(first, home, starter);
    if let Some(store) = store {
        if let Err(e) = state.keep_in(store) {
            eprintln!("tf ui: {e}: the sessions live in memory only");
        }
    }
    let shared = Arc::new(Shared {
        port,
        state: Mutex::new(state),
        changed: Condvar::new(),
        pages: AtomicUsize::new(0),
        windows: AtomicUsize::new(0),
        view: Mutex::default(),
        opened: AtomicU64::new(0),
        stopping: AtomicBool::new(false),
    });
    if let Some(home) = home_of_logs {
        let shared = Arc::clone(&shared);
        thread::spawn(move || follow_logs(&shared, &home, poll));
    }
    account::ask(&shared);
    let hooks = Arc::clone(&shared);
    thread::spawn(move || run_hooks(&hooks));
    let poller = Arc::clone(&shared);
    thread::spawn(move || {
        let mut failing = false;
        let mut rests = HashMap::new();
        loop {
            thread::sleep(poll);
            pump(&poller, &mut rests);
            match source() {
                Ok(sources) => {
                    failing = false;
                    // the files that share ids are named once, and again when the pairs change
                    let shared_now = shared_ids(&sources);
                    if shared_now != said {
                        shared_now.iter().for_each(|l| eprintln!("{l}"));
                        said = shared_now;
                    }
                    let mut st = poller.state.lock().unwrap();
                    st.sources = sources;
                    st.render_and_tell(&poller);
                }
                // keep the last good graph; say it once per streak of errors
                Err(e) if !failing => {
                    failing = true;
                    eprintln!("{e}");
                }
                Err(_) => {}
            }
        }
    });
    thread::spawn(move || {
        for conn in listener.incoming().flatten() {
            let shared = Arc::clone(&shared);
            thread::spawn(move || {
                let _ = handle(conn, &shared);
            });
        }
    });
    Ok(())
}

fn open_browser(url: &str) {
    let opener = if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    if Command::new(opener).arg(url).output().is_err() {
        eprintln!("tf ui: cannot run `{opener}`, open {url} yourself");
    }
}

/// What the reader keeps of a file between the polls.
struct Cached {
    text: String,
    doc: Document,
}

/// The reader of the sources: the registered `.tf` of `home` (the index is read on every poll),
/// each from the disk. What cannot be read is said once per streak and left out; the other files
/// are still read.
struct Reader {
    home: PathBuf,
    cache: HashMap<PathBuf, Cached>,
    said: BTreeSet<String>,
}

impl Reader {
    fn new(home: PathBuf) -> Reader {
        Reader {
            home,
            cache: HashMap::new(),
            said: BTreeSet::new(),
        }
    }

    fn read(&mut self) -> Vec<Source> {
        let mut notes = BTreeSet::new();
        let mut out = Vec::new();
        for root in index::roots(&self.home, &index::read(&self.home)) {
            let path = index::tf_md(&root);
            let text = match std::fs::read_to_string(&path) {
                Ok(t) => t,
                Err(e) => {
                    notes.insert(format!("tf ui: {}: {e}", path.display()));
                    continue;
                }
            };
            let tags = tags::read(&path).unwrap_or_else(|e| {
                notes.insert(format!("tf ui: {e}"));
                Default::default()
            });
            let old = self.cache.get(&root);
            let changed = old.is_none_or(|c| c.text != text);
            let doc = match old {
                Some(c) if !changed => c.doc.clone(),
                _ => Document::parse(&text),
            };
            out.push(Source {
                root: root.clone(),
                doc: doc.clone(),
                tags,
            });
            self.cache.insert(root, Cached { text, doc });
        }
        // a note is said when it appears, not on every poll
        for n in notes.difference(&self.said) {
            eprintln!("{n}");
        }
        self.said = notes;
        out
    }
}

pub fn run(args: &[String]) -> ExitCode {
    let Ok(opts) = parse_args(args) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let result = if opts.restart {
        restart(opts)
    } else if opts.serve {
        run_server(&opts)
    } else {
        connect(&opts)
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

/// The record of the running server: `port=` and `pid=` in `$HOME/.tf/.ui`.
pub fn record(home: &Path) -> PathBuf {
    home.join(".tf").join(".ui")
}

/// The value of `key=` in the lines of the record or of a ping.
fn field<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines()
        .find_map(|l| Some(l.strip_prefix(key)?.strip_prefix('=')?.trim()))
}

/// The port of the record of `home`, for the commands that talk to the server.
pub fn recorded_port(home: &Path) -> Option<u16> {
    let text = std::fs::read_to_string(record(home)).ok()?;
    field(&text, "port")?.parse().ok()
}

/// What a server says of itself.
#[derive(Debug, PartialEq)]
struct Ping {
    version: String,
    pid: u32,
    /// The connected pages, and the native windows among them.
    pages: usize,
    windows: usize,
    /// The seconds since the browser was opened for it.
    opened: Option<u64>,
}

/// One request to `127.0.0.1:port`: the status and the body; None when nothing answers.
pub fn request(port: u16, method: &str, path: &str, body: &str) -> Option<(u16, String)> {
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let mut s = TcpStream::connect_timeout(&addr, Duration::from_secs(2)).ok()?;
    let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
    write!(
        s,
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .ok()?;
    let mut out = String::new();
    let _ = s.read_to_string(&mut out);
    let status = out.split_whitespace().nth(1)?.parse().ok()?;
    let body = out.split_once("\r\n\r\n").map_or("", |(_, b)| b);
    Some((status, body.to_string()))
}

/// Asks the port whether a tf ui answers there.
fn ping(port: u16) -> Option<Ping> {
    let (status, body) = request(port, "GET", "/ping", "")?;
    if status != 200 || body.lines().next() != Some("tf ui") {
        return None;
    }
    Some(Ping {
        version: field(&body, "version").unwrap_or("").to_string(),
        pid: field(&body, "pid")?.parse().ok()?,
        pages: field(&body, "pages")?.parse().ok()?,
        windows: field(&body, "native")?.parse().ok()?,
        opened: field(&body, "opened").and_then(|s| s.parse().ok()),
    })
}

/// The server of the record of `home`, when it answers: its port and what it says. A record whose
/// port is answered by another process (another pid) is stale.
fn running(home: &Path) -> Option<(u16, Ping)> {
    let text = std::fs::read_to_string(record(home)).ok()?;
    let port: u16 = field(&text, "port")?.parse().ok()?;
    let pid: u32 = field(&text, "pid")?.parse().ok()?;
    ping(port).filter(|p| p.pid == pid).map(|p| (port, p))
}

/// The port of the server that runs, for the other commands.
pub fn running_port(home: &Path) -> Option<u16> {
    running(home).map(|(port, _)| port)
}

/// Whether a server still answers on the port.
pub fn answers(port: u16) -> bool {
    ping(port).is_some()
}

/// `--quiet` opens again only after this many seconds: a page takes a moment to connect.
const OPEN_GRACE: u64 = 10;

/// What a call of `tf ui` opens.
#[derive(Debug, PartialEq)]
enum Opens {
    Nothing,
    /// The native window: a new one, or the open one comes to the front.
    Window,
    /// The browser, at this path of the server.
    Browser(&'static str),
}

/// One rule for every call, from its options and from what the server says of its pages.
fn opens(opts: &Opts, p: &Ping) -> Opens {
    let fresh = p.opened.is_some_and(|secs| secs < OPEN_GRACE);
    match opts {
        o if o.no_open => Opens::Nothing,
        o if o.web && p.windows > 0 => Opens::Browser("?view=native"),
        o if o.web => Opens::Browser(""),
        o if o.quiet && (p.pages > 0 || fresh) => Opens::Nothing,
        _ => Opens::Window,
    }
}

/// The native window is an app of macOS.
#[cfg(target_os = "macos")]
fn open_window(home: &Path, _url: &str) -> Result<(), String> {
    crate::bundle::open(home)
        .map_err(|e| format!("tf ui: no window: {e}\n`tf ui --web` opens the browser"))
}

#[cfg(not(target_os = "macos"))]
fn open_window(_home: &Path, url: &str) -> Result<(), String> {
    open_browser(url);
    Ok(())
}

/// Says where the server is and opens what the call asks for.
fn announce(home: &Path, port: u16, p: &Ping, opts: &Opts) -> Result<(), String> {
    let url = format!("http://127.0.0.1:{port}/");
    println!("tf ui: {url}");
    if p.version != version::text() {
        eprintln!(
            "tf ui: the server is tf {}, this is tf {}: `tf ui restart` starts the new one (the sessions are kept in ~/.tf/.tf.db)",
            p.version,
            version::text()
        );
    }
    let opens = opens(opts, p);
    if opens != Opens::Nothing {
        let _ = request(port, "POST", "/opened", "");
    }
    match opens {
        Opens::Nothing => {}
        Opens::Window => open_window(home, &url)?,
        Opens::Browser(at) => open_browser(&format!("{url}{at}")),
    }
    Ok(())
}

/// `tf ui`: finds the running server or starts one, detached, and returns.
fn connect(opts: &Opts) -> Result<(), String> {
    let home = index::home().ok_or("tf ui: $HOME is not set")?;
    if let Some((port, p)) = running(&home) {
        return announce(&home, port, &p, opts);
    }
    let tf = home.join(".tf");
    let io = |what: &Path, e: std::io::Error| format!("tf ui: {}: {e}", what.display());
    std::fs::create_dir_all(&tf).map_err(|e| io(&tf, e))?;
    // one starts, the others wait for it: the lock is held until this call returns
    let lock_path = tf.join(".ui.lock");
    let lock = std::fs::File::create(&lock_path).map_err(|e| io(&lock_path, e))?;
    lock.lock().map_err(|e| io(&lock_path, e))?;
    if let Some((port, p)) = running(&home) {
        return announce(&home, port, &p, opts);
    }
    let log_path = tf.join(".ui.log");
    let log = std::fs::File::create(&log_path).map_err(|e| io(&log_path, e))?;
    let exe = std::env::current_exe().map_err(|e| format!("tf ui: {e}"))?;
    let mut cmd = Command::new(exe);
    cmd.args(["ui", "--serve"]);
    if let Some(port) = opts.port {
        cmd.args(["--port", &port.to_string()]);
    }
    cmd.current_dir(&home)
        .stdin(Stdio::null())
        .stdout(log.try_clone().map_err(|e| io(&log_path, e))?)
        .stderr(log);
    detach(&mut cmd);
    let mut child = cmd.spawn().map_err(|e| format!("tf ui: {e}"))?;
    for _ in 0..100 {
        if let Some((port, p)) = running(&home) {
            return announce(&home, port, &p, opts);
        }
        if let Ok(Some(status)) = child.try_wait() {
            let said = std::fs::read_to_string(&log_path).unwrap_or_default();
            return Err(format!(
                "tf ui: the server stopped at once ({status}): {}",
                said.trim()
            ));
        }
        thread::sleep(Duration::from_millis(100));
    }
    Err(format!(
        "tf ui: the server did not answer in 10 seconds, see {}",
        log_path.display()
    ))
}

/// Makes the command a process of its own session: it has no terminal and is not in the process
/// group of its caller, so it lives on when the caller, its shell or its agent goes.
#[cfg(unix)]
pub fn detach(cmd: &mut Command) {
    use std::os::unix::process::CommandExt;
    extern "C" {
        fn setsid() -> i32;
    }
    // SAFETY: `setsid` is async-signal-safe and is the only thing done between fork and exec.
    unsafe {
        cmd.pre_exec(|| {
            setsid();
            Ok(())
        });
    }
}

#[cfg(not(unix))]
pub fn detach(_cmd: &mut Command) {}

/// `tf ui --serve`: the server, in the foreground of the process `tf ui` starts detached.
fn run_server(opts: &Opts) -> Result<(), String> {
    let home = index::home().ok_or("tf ui: $HOME is not set")?;
    let listener = match opts.port {
        Some(port) => TcpListener::bind(("127.0.0.1", port))
            .map_err(|e| format!("tf ui: cannot listen on 127.0.0.1:{port}: {e}"))?,
        // the default port may be taken by something else: any free port then
        None => TcpListener::bind(("127.0.0.1", DEFAULT_PORT))
            .or_else(|_| TcpListener::bind(("127.0.0.1", 0)))
            .map_err(|e| format!("tf ui: cannot listen on 127.0.0.1: {e}"))?,
    };
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let mut reader = Reader::new(home.clone());
    // the `PATH` claude is started with is the one of the login shell when the server starts
    let shell = std::env::var_os("SHELL").filter(|s| !s.is_empty());
    let logs = home.join(".tf").join(".agents");
    let starter = Start {
        account: true,
        ..Start::of_shell(logs, shell.as_deref().map(Path::new))
    };
    // the state of the ui outlives the server: the sessions are in the store
    let store = match Store::open(&store::file(&home)) {
        Ok(store) => Some(store),
        Err(e) => {
            eprintln!("tf ui: {e}: the sessions live in memory only");
            None
        }
    };
    serve(
        listener,
        move || Ok(reader.read()),
        POLL,
        Some(home.clone()),
        starter,
        store,
    )?;
    let path = record(&home);
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, format!("port={port}\npid={}\n", std::process::id()))
        .and_then(|_| std::fs::rename(&tmp, &path))
        .map_err(|e| format!("tf ui: {}: {e}", path.display()))?;
    eprintln!(
        "tf ui: http://127.0.0.1:{port}/ serves the .tf of {} (`tf roots`), tf {}",
        index::file(&home).display(),
        version::text()
    );
    loop {
        thread::park();
    }
}

/// The first half of a restart: stops the server of the record. A record nothing answers for is stale: it is
/// dropped and nothing is killed, so a reused pid is never hit.
fn stop() -> Result<(), String> {
    let home = index::home().ok_or("tf ui: $HOME is not set")?;
    let Some((port, p)) = running(&home) else {
        let _ = std::fs::remove_file(record(&home));
        println!("tf ui: no ui is running");
        return Ok(());
    };
    let killed = Command::new("kill")
        .arg(p.pid.to_string())
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if !killed {
        return Err(format!("tf ui: cannot stop pid {} (port {port})", p.pid));
    }
    for _ in 0..30 {
        if ping(port).is_none() {
            let _ = std::fs::remove_file(record(&home));
            println!("tf ui: stopped http://127.0.0.1:{port}/");
            return Ok(());
        }
        thread::sleep(Duration::from_millis(100));
    }
    Err(format!("tf ui: pid {} still answers on port {port}", p.pid))
}

/// How the new server of a restart is started, from the `port` of the old one and what it said: on
/// the same port when no other is asked for, and with no window when a page is open there, as the
/// page connects again by itself.
fn replacing(opts: Opts, port: u16, old: &Ping) -> Opts {
    let same = opts.port.is_none_or(|p| p == port);
    Opts {
        port: opts.port.or(Some(port)),
        no_open: opts.no_open || (same && old.pages > 0),
        ..opts
    }
}

/// `tf ui restart`: stops the server, then `tf ui`. With no server running it only starts one.
fn restart(opts: Opts) -> Result<(), String> {
    let home = index::home().ok_or("tf ui: $HOME is not set")?;
    let Some((port, old)) = running(&home) else {
        return connect(&opts);
    };
    stop()?;
    let opts = replacing(opts, port, &old);
    connect(&opts)?;
    if opts.port == Some(port) && old.pages > 0 && old.version != version::text() {
        println!("tf ui: the open page loads the new version by itself");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::transcript::SkillUse;

    impl State {
        /// A reading with no question to the index of the code.
        fn log(&mut self, claude: &str, said: &[Entry], used: &[Usage], skills: &[SkillUse]) {
            let all = (said.to_vec(), used.to_vec(), skills.to_vec(), Vec::new());
            self.keep_log(claude, &all);
        }
    }
    use crate::transcript::Kind as Said;

    const DOC: &str = "## [done] first \"one\"\n`1` `t`\\\n`>2`\n\n## [todo] second\n`2`\\\n`<1` `>99`\n\n## [done] lone\n`3`\n\n## [todo] small\n`4`\\\n`>5`\n\n## [todo] end\n`5`\n\n## [done] big a\n`6`\\\n`>7`\n\n## [todo] big b\n`7`\\\n`>8`\n\n## [todo] big c\n`8`\n";
    /// The home of the tests, and the home folder of the one project most of them have.
    const HOME: &str = "/h";
    const P: &str = "/h/dev/p";

    fn src(root: &str, text: &str) -> Source {
        Source {
            root: PathBuf::from(root),
            doc: Document::parse(text),
            tags: Default::default(),
        }
    }

    #[test]
    fn the_descriptions_of_the_tags_go_with_their_project() {
        let mut a = src("/h/dev/a", "## [todo] a\n`1` `cli`\n");
        a.tags.insert("cli".into(), "says \"this\"".into());
        let mut b = src("/h/dev/b", "");
        b.tags.insert("cli".into(), "that".into());
        let json = graph(&[a, b], &[], true);
        let want = r#""tags":[{"name":"cli","root":"dev/a","desc":"says \"this\""},{"name":"cli","root":"dev/b","desc":"that"}],"#;
        assert!(json.contains(want), "{json}");
    }

    /// The graph of some sources, with no session.
    fn graph(sources: &[Source], sessions: &[Session], all: bool) -> String {
        let home = Some(Path::new(HOME));
        let desk = Desk {
            sessions,
            ..Desk::default()
        };
        graph_json(sources, home, &desk, all)
    }

    /// The graph of one file, of the project `P`.
    fn one(text: &str, sessions: &[Session], all: bool) -> String {
        graph(&[src(P, text)], sessions, all)
    }

    fn ids(json: &str) -> Vec<u64> {
        json.split("\"sessions\":")
            .next()
            .unwrap()
            .split("{\"id\":")
            .skip(1)
            .map(|r| r.split(',').next().unwrap().parse().unwrap())
            .collect()
    }

    #[test]
    fn the_commits_of_a_task_go_out_with_it_and_with_its_session() {
        let doc = "## [done] a\n`1`\\\n`@aaaa111` `@bbbb222`\n\n## [done] b\n`2`\\\n`@aaaa111`\n";
        let sessions = [Session {
            id: 1,
            root: PathBuf::from(P),
            tasks: vec![(1, Status::Done), (2, Status::Done)],
            at: 1,
            ended: Some(2),
            ..Session::default()
        }];
        let desk = Desk {
            sessions: &sessions,
            ..Desk::default()
        };
        let json = graph_json(&[src(P, doc)], None, &desk, true);
        let both = "\"commits\":[\"aaaa111\",\"bbbb222\"]";
        // on the first task and on the session, each commit once
        assert_eq!(json.matches(both).count(), 2, "{json}");
        assert_eq!(json.matches("\"commits\":[\"aaaa111\"]").count(), 1);
    }

    #[test]
    fn the_priority_of_a_task_goes_out_when_it_is_set() {
        let json = one(
            "## [todo] a\n`1` `!bug` `+high` `t`\n\n## [todo] b\n`2`\n",
            &[],
            true,
        );
        let want = r#""state":"todo","type":"bug","priority":"high","tags":["t"]"#;
        assert!(json.contains(want), "{json}");
        assert_eq!(json.matches("priority").count(), 1);
    }

    #[test]
    fn a_cancelled_task_goes_out_without_the_strike_of_its_title() {
        let json = one("## [rip] ~~a `b`~~\n`1`\n", &[], true);
        let want = r#""title":"a `b`","state":"rip""#;
        assert!(json.contains(want), "{json}");
    }

    #[test]
    fn a_cause_is_a_link_of_its_own_and_joins_the_tree() {
        let doc = "## [todo] a\n`1`\\\n`<2`\n\n## [done] q\n`2` `!question`\\\n`^1` `^3` `^99`\n\n## [done] old\n`3`\n";
        let port = server(vec![src(P, doc)]);
        let json = get(port, "/graph");
        assert!(
            json.contains("\"edges\":[[2,1]],\"causes\":[[1,2],[3,2]]"),
            "{json}"
        );
    }

    #[test]
    fn json_escapes_and_keeps_known_edges() {
        let json = one(DOC, &[], true);
        assert!(json.contains("{\"id\":1,\"title\":\"first \\\"one\\\"\",\"state\":\"done\",\"tags\":[\"t\"],\"root\":\"dev/p\",\"projects\":[\"dev/p\"],\"size\":2,\"body\":\"\",\"notes\":[],\"blocked\":false,\"noplay\":\"done: only an open task is played\",\"locked\":false}"), "{json}");
        assert!(json.ends_with(
            "\"edges\":[[1,2],[4,5],[6,7],[7,8]],\"causes\":[],\"sessions\":[],\"history\":[],\"planned\":[]}"
        ));
    }

    #[test]
    fn json_has_the_body_and_the_notes() {
        let json = one("## [todo] a\n`1`\n\nSome *words*.\n\n<details><summary>A</summary>\n\nA: noted\n\n</details>\n", &[], true);
        assert!(json.contains("\"body\":\"Some *words*.\",\"notes\":[{\"k\":\"A\",\"text\":\"noted\"}],\"blocked\":false"), "{json}");
    }

    #[test]
    fn trees_come_biggest_first_and_closed_loners_only_with_all() {
        assert_eq!(ids(&one(DOC, &[], false)), [6, 7, 8, 1, 2, 4, 5]);
        assert_eq!(ids(&one(DOC, &[], true)), [6, 7, 8, 1, 2, 4, 5, 3]);
        assert_eq!(one(DOC, &[], false), one(DOC, &[], false));
    }

    #[test]
    fn a_task_is_blocked_by_its_open_blockers_only_and_nothing_is_said_of_git() {
        let doc = "## [done] a\n`1`\\\n`>2`\n\n## [todo] b\n`2`\n\n## [todo] c\n`3`\\\n`>4`\n\n## [todo] d\n`4`\n";
        let json = one(doc, &[], true);
        assert!(whole(&json, 2).contains("\"blocked\":false"), "{json}");
        assert!(whole(&json, 4).contains("\"blocked\":true"), "{json}");
        assert!(!json.contains("\"merge\""), "{json}");
    }

    fn session(id: u64, root: &str, tasks: &[(u64, Status)]) -> Session {
        Session {
            id,
            root: PathBuf::from(root),
            tasks: tasks.to_vec(),
            at: 5,
            ..Session::default()
        }
    }

    #[test]
    fn a_session_goes_out_with_the_tasks_the_files_have() {
        let s = session(2, P, &[(2, Status::Working), (7, Status::Pending)]);
        let json = one("## [todo] b\n`2`\n", std::slice::from_ref(&s), true);
        // the unknown task 7 is left out of the sessions the page gets
        assert!(json.ends_with("\"sessions\":[{\"id\":2,\"root\":\"dev/p\",\"at\":5,\"tasks\":[{\"id\":2,\"status\":\"working\"}]}],\"history\":[],\"planned\":[]}"), "{json}");
    }

    /// Two projects and the home: `a` has a task blocked by one of `b`, and both have a task 7.
    fn world() -> Vec<Source> {
        vec![
            src(HOME, "## [todo] home\n`100`\\\n`/dev/b`\n"),
            src(
                "/h/dev/a",
                "## [todo] a one\n`10`\\\n`<20`\n\n## [todo] a seven\n`7`\n\n## [todo] a goal\n`11`\n",
            ),
            src(
                "/h/dev/b",
                "## [done] b one\n`20`\\\n`/sub` `/`\n\n## [todo] b seven\n`7`\n\n## [todo] b two\n`21`\n\n## [todo] b goal\n`22`\n",
            ),
            src("/srv/x", "## [todo] far\n`30`\n"),
        ]
    }

    fn node(json: &str, id: u64) -> String {
        let from = json.find(&format!("{{\"id\":{id},\"title\"")).unwrap();
        json[from..].split("\"size\"").next().unwrap().to_string()
    }

    /// The whole node of the task `id`, up to its last field (`locked`).
    fn whole(json: &str, id: u64) -> String {
        let from = json.find(&format!("{{\"id\":{id},\"title\"")).unwrap();
        let rest = &json[from..];
        let last = rest.find("\"locked\":").unwrap();
        rest[..last + rest[last..].find('}').unwrap() + 1].to_string()
    }

    #[test]
    fn a_task_a_running_session_holds_is_in_progress_and_a_done_one_has_its_session() {
        let (u, v) = (
            "d746a8bc-01a1-4548-94b5-e74de1e25e00",
            "11111111-2222-4333-8444-555555555555",
        );
        let doc = format!(
            "## [todo] held\n`1`\n\n## [todo] also held\n`2` `!bug`\n\n## [todo] free\n`3`\n\n## [backlog] later\n`4`\n\n## [done] closed\n`5`\\\n`{v}`\n\n## [done] no chip\n`6`\n"
        );
        let mut s = session(
            1,
            P,
            &[
                (1, Status::Pending),
                (2, Status::Working),
                (4, Status::Pending),
                (5, Status::Done),
            ],
        );
        s.claude = Some(u.to_string());
        s.run = Some(7);
        let json = one(&doc, std::slice::from_ref(&s), true);
        let resume = |c: &str| format!("\"session\":\"{c}\",\"resume\":\"tf resume {c}\"");
        // an open task of the session: in progress, with the session of the agent
        for id in [1, 2] {
            let n = whole(&json, id);
            assert!(n.contains("\"state\":\"inprogress\""), "{n}");
            assert!(n.contains(&resume(u)), "{n}");
        }
        // a backlog task or a closed one of the session keeps its state; the chip is the session
        let n = whole(&json, 4);
        assert!(
            n.contains("\"state\":\"backlog\"") && !n.contains("\"session\""),
            "{n}"
        );
        let n = whole(&json, 5);
        assert!(
            n.contains("\"state\":\"done\"") && n.contains(&resume(v)),
            "{n}"
        );
        // a task no session holds, and a done one with no chip, have none
        for id in [3, 6] {
            assert!(!whole(&json, id).contains("\"session\""));
        }
        assert!(whole(&json, 3).contains("\"state\":\"todo\""));
        // a session that is over holds nothing; one with no known Claude session holds in progress only
        s.ended = Some(9);
        let json = one(&doc, std::slice::from_ref(&s), true);
        assert!(whole(&json, 1).contains("\"state\":\"todo\""));
        s.ended = None;
        s.claude = None;
        let json = one(&doc, std::slice::from_ref(&s), true);
        let n = whole(&json, 1);
        assert!(
            n.contains("\"state\":\"inprogress\"") && !n.contains("\"session\""),
            "{n}"
        );
    }

    #[test]
    fn the_tasks_of_every_source_are_one_picture_with_links_across_them() {
        let json = graph(&world(), &[], true);
        // the tree of the link across the files comes first: it is the biggest
        assert_eq!(ids(&json), [10, 20, 100, 7, 11, 21, 22, 30]);
        assert!(json.contains("\"edges\":[[20,10]]"), "{json}");
        assert!(
            whole(&json, 10).contains("\"blocked\":false"),
            "its blocker in the other file is closed"
        );
        assert!(json.contains("a seven") && !json.contains("b seven"));
        assert!(json.matches("\"id\":7,").count() == 1);
        assert_eq!(
            shared_ids(&world()),
            ["tf ui: /h/dev/b/.tf/tf.md shares 1 task id(s) with /h/dev/a/.tf/tf.md: of those only the tasks of /h/dev/a/.tf/tf.md are drawn (see `tf sync`)"]
        );
    }

    #[test]
    fn a_project_is_the_chip_or_the_home_folder_relative_to_home() {
        let json = graph(&world(), &[], true);
        // no chip: the home folder of the `.tf`
        assert!(node(&json, 10).ends_with("\"root\":\"dev/a\",\"projects\":[\"dev/a\"],"));
        assert!(node(&json, 30).ends_with("\"root\":\"/srv/x\",\"projects\":[\"/srv/x\"],"));
        // a chip is joined to the home folder: a task of `~/.tf` about `dev/b` is in that project
        assert!(node(&json, 100).ends_with("\"root\":\"~\",\"projects\":[\"dev/b\"],"));
        assert!(
            node(&json, 20).ends_with("\"root\":\"dev/b\",\"projects\":[\"dev/b/sub\",\"dev/b\"],")
        );
    }

    fn call_as(port: u16, method: &str, path: &str, body: &str, root: &str) -> String {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        // a root, or whole header lines
        let header = match root {
            "" => String::new(),
            r if r.contains(':') => r.to_string(),
            r => format!("Tf-Root: {r}\r\n"),
        };
        write!(
            s,
            "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n{header}Content-Length: {}\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).unwrap();
        out
    }

    fn call(port: u16, method: &str, path: &str, body: &str) -> String {
        call_as(port, method, path, body, "")
    }

    /// A start that is never used: no test of it plays a task of a project nobody listens in.
    fn no_start() -> Start {
        Start {
            hooks: false,
            ..Start::inherit(PathBuf::from("/nowhere/.agents"))
        }
    }

    /// A server over `sources` that starts no agent; returns its port.
    fn server(sources: Vec<Source>) -> u16 {
        server_of(sources, Path::new(HOME), no_start())
    }

    fn server_of(sources: Vec<Source>, home: &Path, starter: Starter) -> u16 {
        server_over(sources, home, starter, None)
    }

    /// A server that keeps its sessions in `store`.
    fn server_over(
        sources: Vec<Source>,
        home: &Path,
        starter: Starter,
        store: Option<Store>,
    ) -> u16 {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        serve(
            listener,
            move || Ok(sources.clone()),
            Duration::from_millis(20),
            Some(home.to_path_buf()),
            starter,
            store,
        )
        .unwrap();
        port
    }

    #[test]
    fn only_the_graph_with_the_closed_tasks_says_it_is_whole() {
        let port = server_over(vec![src(P, DOC)], Path::new(HOME), no_start(), None);
        assert!(get(port, "/graph?all=1").contains("{\"all\":true,"));
        assert!(get(port, "/graph").contains("{\"all\":false,"));
    }

    #[test]
    fn the_sessions_outlive_the_server_in_the_store() {
        let file = store::TempDb::new("outlive");
        let none = no_start;
        let server = || {
            let store = Store::open(&file.0).unwrap();
            server_over(vec![src(P, DOC)], Path::new(HOME), none(), Some(store))
        };
        let sessions = |port| {
            let graph = get(port, "/graph?all=1");
            graph.split("\"sessions\":").nth(1).unwrap().to_string()
        };
        // a session that runs and one that ended, through the requests an agent makes
        let first = server();
        assert!(call(first, "POST", "/session", "2 4").ends_with("\r\n\r\n1"));
        assert!(call(first, "POST", "/session/1/update", "4 working").starts_with("HTTP/1.1 200"));
        assert!(call(first, "POST", "/session", "5").ends_with("\r\n\r\n2"));
        assert!(call(first, "DELETE", "/session/2", "").starts_with("HTTP/1.1 200"));
        let before = sessions(first);
        assert!(before.contains("\"history\":[{\"id\":2,"), "{before}");
        // another server over the same file, as after `tf stop` and `tf ui`: the same page
        let second = server();
        assert_eq!(sessions(second), before);
        // the running session goes on there: its agent speaks to the new server
        assert!(call(second, "POST", "/session/1/update", "4 done").starts_with("HTTP/1.1 200"));
        assert!(call(second, "DELETE", "/session/1", "").starts_with("HTTP/1.1 200"));
        let (kept, _) = Store::open(&file.0).unwrap().sessions().unwrap();
        // in the order they started; both ended, the second one by the second server
        let ended: Vec<u64> = kept.iter().filter_map(|s| s.ended.map(|_| s.id)).collect();
        assert_eq!(ended, [1, 2]);
        assert_eq!(kept[0].tasks, [(2, Status::Pending), (4, Status::Done)]);
    }

    /// The session in the graph `json`, up to its tasks.
    fn whole_session(json: &str, session: u64) -> String {
        let of = json.split("\"sessions\":[").nth(1).unwrap();
        let of = of.split(&format!("{{\"id\":{session},\"root\"")).nth(1);
        of.unwrap().split("\"tasks\"").next().unwrap().to_string()
    }

    #[test]
    fn the_log_of_a_conversation_is_cut_into_its_sessions() {
        let file = store::TempDb::new("log");
        let mut st = State::new(vec![src(P, DOC)], None, no_start());
        st.keep_in(Store::open(&file.0).unwrap()).unwrap();
        let entry = |pos: u64, at: u64, kind: Said, text: &str| Entry {
            pos,
            at,
            kind,
            head: String::new(),
            text: text.into(),
        };
        let texts = |st: &State, session: u64| -> Vec<String> {
            let log: serde_json::Value =
                serde_json::from_str(&st.log_json(session).unwrap()).unwrap();
            let of = log.as_array().unwrap().iter();
            of.map(|e| e["text"].as_str().unwrap().to_string())
                .collect()
        };
        st.begin(&[2], None, None, Some(CLAUDE)).unwrap();
        // what was said while the session planned is there after it: nothing is ever cleared
        let plan = [
            entry(1, 10, Said::Owner, "plan a"),
            entry(2, 11, Said::Plan, "the plan"),
            entry(3, 12, Said::Agent, "done"),
        ];
        st.log(CLAUDE, &plan, &[], &[]);
        st.end(1).unwrap();
        st.sessions[0].ended = Some(20);
        st.log(CLAUDE, &[entry(4, 21, Said::Agent, "my report")], &[], &[]);
        assert_eq!(texts(&st, 1), ["plan a", "the plan", "done", "my report"]);
        // the next session of the conversation starts at the next message of the owner; what is
        // read twice is kept once
        st.log(CLAUDE, &[entry(5, 30, Said::Owner, "now b")], &[], &[]);
        st.begin(&[5], None, None, Some(CLAUDE)).unwrap();
        st.log(
            CLAUDE,
            &[
                entry(5, 30, Said::Owner, "now b"),
                entry(6, 31, Said::Agent, "I look"),
            ],
            &[],
            &[],
        );
        assert_eq!(texts(&st, 1).len(), 4);
        assert_eq!(texts(&st, 2), ["now b", "I look"]);
        assert_eq!((st.logs[&1], st.logs[&2]), (4, 2));
        assert!(st.log_json(99).is_err());
        // what each used is cut the same way, and an answer read twice counts once
        let used = |id: &str, pos: u64, planning: bool, out: u64| Usage {
            model: if id == "b" {
                "x".into()
            } else {
                "opus-5-6".into()
            },
            cost: (id != "b").then_some(out * 20_000),
            id: id.into(),
            pos,
            planning,
            secs: 60,
            out,
            ..Usage::default()
        };
        let all = [
            used("a", 2, true, 5),
            used("b", 3, false, 7),
            used("c", 6, false, 9),
            used("d", 3, false, 100),
        ];
        st.log(CLAUDE, &[], &all, &[]);
        st.log(CLAUDE, &[], &all[1..], &[]);
        let outs = |st: &State, session: u64| {
            st.stats[&session].clone().map(|of| {
                let row = |u: &Spent| (u.model.clone(), u.secs, u.out, u.unpriced);
                of.iter().map(row).collect::<Vec<_>>()
            })
        };
        let (opus, other) = (
            |out| ("opus-5-6".to_string(), 60, out, 0),
            ("x".to_string(), 60, 7, 1),
        );
        assert_eq!(outs(&st, 1), [vec![opus(5)], vec![opus(100), other]]);
        assert_eq!(outs(&st, 2), [vec![], vec![opus(9)]]);
        st.render();
        let json = whole_session(&st.all, 1);
        assert!(json.contains(r#""stats":[[["opus-5-6",60,0,0,5,100,0]],[["opus-5-6",60,0,0,100,2000,0],["x",60,0,0,7,0,1]]]"#), "{json}");
        // its questions to the index of the code are the ones of its part of the conversation
        let ask = |pos: u64| transcript::CodeUse {
            id: pos.to_string(),
            pos,
            command: "explore".into(),
            secs: 2,
            size: 90,
        };
        st.keep_log(
            CLAUDE,
            &(vec![], vec![], vec![], vec![ask(2), ask(3), ask(5)]),
        );
        st.render();
        assert!(whole_session(&st.all, 1).contains(r#""code":[["explore",2,4,180]]"#));
        assert!(whole_session(&st.all, 2).contains(r#""code":[["explore",1,2,90]]"#));
        // another conversation has none of it, and what no session has is not kept
        st.log(
            "11111111-2222-4333-8444-555555555555",
            &[entry(1, 1, Said::Owner, "x")],
            &[],
            &[],
        );
        assert_eq!(st.logged(), [(CLAUDE.to_string(), Some(6))]);
        // a server that starts again has the same logs
        st.persist();
        let mut again = State::new(vec![src(P, DOC)], None, no_start());
        again.keep_in(Store::open(&file.0).unwrap()).unwrap();
        assert_eq!(texts(&again, 1), texts(&st, 1));
        assert_eq!(texts(&again, 2), texts(&st, 2));
        // the oldest session leaves the history: its part goes, the rest stays
        let old = again.sessions[0].clone();
        again.drop_log(&old);
        assert!(texts(&again, 1).is_empty());
        assert_eq!(texts(&again, 2), ["now b", "I look"]);
        // and stays away when the whole transcript is read again
        again.log(CLAUDE, &plan, &all, &[]);
        assert!(texts(&again, 1).is_empty() && !again.stats.contains_key(&1));
        assert_eq!(outs(&again, 2), [vec![], vec![opus(9)]]);
    }

    #[test]
    fn the_transcript_of_a_session_is_followed_and_given_to_the_page() {
        let file = store::TempDb::new("follow");
        let home = std::env::temp_dir().join(format!("tf-follow-{}", std::process::id()));
        let dir = home.join(".claude/projects/-p");
        std::fs::create_dir_all(&dir).unwrap();
        let line = |text: &str| {
            format!("{{\"type\":\"user\",\"timestamp\":\"2026-10-18T11:00:01Z\",\"origin\":{{\"kind\":\"human\"}},\"message\":{{\"content\":\"{text}\"}}}}\n")
        };
        let path = dir.join(format!("{CLAUDE}.jsonl"));
        std::fs::write(&path, line("one")).unwrap();
        let store = Store::open(&file.0).unwrap();
        let port = server_over(vec![src(P, DOC)], &home, no_start(), Some(store));
        call_as(port, "POST", "/session", "2", &me());
        until(port, "\"log\":1");
        std::fs::write(&path, line("one") + &line("two")).unwrap();
        until(port, "\"log\":2");
        let log = get(port, "/session/1/log");
        assert!(
            log.contains("\"text\":\"one\"") && log.contains("\"text\":\"two\""),
            "{log}"
        );
        assert!(get(port, "/session/77/log").starts_with("HTTP/1.1 404"));
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn the_end_of_a_session_is_chosen_in_its_planning() {
        let port = server(vec![src(P, DOC)]);
        let _page = page(port);
        let say = |body: &str| {
            let said = call_as(port, "POST", "/hook", body, &me());
            said.split("\r\n\r\n").nth(1).unwrap().to_string()
        };
        call_as(port, "POST", "/session", "2", &me());
        say(PROMPT);
        // a plan that never asked goes back, and the owner does not see it
        assert_eq!(say(EXIT), r#"{"end":"missing"}"#);
        assert!(!get(port, "/graph").contains("\"approve\":true"));
        // the question needs no cause; it is one of the plan, not the end of the work
        let asks = hooked(port, END_FIRST);
        let g = until(port, "\"awaits\":\"page\"");
        assert!(g.contains("\"header\":\"End session\"") && !g.contains("\"ends\":true"));
        call(port, "POST", "/plan/1/answer", "q1 close");
        assert!(asks.join().unwrap().contains("close"));
        let finalizes = || get(port, "/graph").contains("\"finalizing\":true");
        assert!(!finalizes());
        // the answer may change until the approval, and the plan that waits goes back with it
        let waits = hooked(port, EXIT);
        until(port, "\"approve\":true");
        call(port, "POST", "/plan/1/answer", "q1 commit");
        assert_eq!(
            waits.join().unwrap(),
            r#"{"changed":{"How does it end?":"commit"}}"#
        );
        // nothing is finalized while it plans
        let ends = || call_as(port, "POST", "/session/1/finalize", "", &me());
        assert!(ends().starts_with("HTTP/1.1 409"), "{}", ends());
        let waits = hooked(port, EXIT);
        until(port, "\"approve\":true");
        call(port, "POST", "/plan/1/start", "");
        assert_eq!(waits.join().unwrap(), r#"{"start":true}"#);
        assert!(!finalizes());
        // the agent does the chosen end; a task that is worked again takes it back
        assert!(ends().starts_with("HTTP/1.1 200"));
        assert!(finalizes());
        call_as(port, "POST", "/session/1/update", "2 working", &me());
        assert!(!finalizes());
        assert!(call_as(port, "POST", "/session/9/finalize", "", &me()).starts_with("HTTP/1.1 4"));
    }

    #[test]
    fn a_plan_with_no_work_of_tf_is_not_asked_how_it_ends() {
        let port = server(vec![src(P, DOC)]);
        let _page = page(port);
        call_as(port, "POST", "/hook", PROMPT, &me());
        let waits = hooked(port, EXIT);
        until(port, "\"approve\":true");
        assert!(!get(port, "/graph").contains("End session"));
        call_as(port, "POST", "/hook", LEFT, &me());
        drop(waits);
    }

    #[test]
    fn the_end_of_a_session_is_asked_outside_plan_mode_and_answered_on_the_page() {
        let port = server(vec![src(P, DOC)]);
        let _page = page(port);
        call_as(port, "POST", "/session", "2", &me());
        const END: &str = r#"{"hook_event_name":"PreToolUse","permission_mode":"default","tool_name":"AskUserQuestion",
            "tool_input":{"questions":[{"question":"Done. How does it end?","header":"End session","options":[{"label":"close"},{"label":"commit"}]}]}}"#;
        let asks = hooked(port, END);
        let g = until(port, "\"awaits\":\"page\"");
        assert!(g.contains("\"ends\":true,\"options\""), "{g}");
        // words of the owner's own are an answer as an option is, and may ask for more work
        call(
            port,
            "POST",
            "/plan/1/answer",
            "q1 commit, then run the job",
        );
        let said = asks.join().unwrap();
        assert!(said.contains("commit, then run the job"), "{said}");
        assert!(!get(port, "/graph").contains("\"awaits\":\"page\""));
        let finalizes = || get(port, "/graph").contains("\"finalizing\":true");
        assert!(!finalizes());
        // an option, chosen on the page: the session does its end now
        let asks = hooked(port, END);
        until(port, "\"awaits\":\"page\"");
        call(port, "POST", "/plan/1/answer", "q2 commit");
        asks.join().unwrap();
        assert!(finalizes());
        // a task that is closed changes nothing, one that starts does
        call_as(port, "POST", "/session/1/update", "2 done", &me());
        assert!(finalizes());
        call_as(port, "POST", "/session/1/update", "2 working", &me());
        assert!(!finalizes());
        // an option chosen in the terminal counts too, until the agent plans again
        let asks = hooked(port, END);
        until(port, "\"awaits\":\"page\"");
        const DONE: &str = r#"{"hook_event_name":"PostToolUse","tool_name":"AskUserQuestion","tool_response":{"answers":{"Done. How does it end?":"close"}}}"#;
        call_as(port, "POST", "/hook", DONE, &me());
        assert!(finalizes());
        const PLAN: &str =
            r#"{"hook_event_name":"UserPromptSubmit","permission_mode":"plan","prompt":"x"}"#;
        call_as(port, "POST", "/hook", PLAN, &me());
        assert!(!finalizes());
        drop(asks);
    }

    #[test]
    fn the_layout_of_the_page_is_kept_by_the_server_and_outlives_it() {
        let file = store::TempDb::new("page");
        let server = |store: Option<Store>| {
            let none = no_start();
            server_over(vec![src(P, DOC)], Path::new(HOME), none, store)
        };
        let body = |answer: String| answer.split_once("\r\n\r\n").unwrap().1.to_string();
        let first = server(Some(Store::open(&file.0).unwrap()));
        assert_eq!(body(get(first, "/layout")), "");
        let sent = "view tasks 0.5 10 20\ncard tasks 2 100 200\n";
        assert!(call(first, "POST", "/layout", sent).starts_with("HTTP/1.1 200"));
        assert!(call(first, "POST", "/layout", "card tasks two 1 2\n").starts_with("HTTP/1.1 400"));
        assert!(call(first, "DELETE", "/layout", "").starts_with("HTTP/1.1 405"));
        assert_eq!(body(get(first, "/layout")), sent);
        // only the page of this server changes it
        let alien = call_as(
            first,
            "POST",
            "/layout",
            "reset tasks\n",
            "Origin: http://evil.example\r\n",
        );
        assert!(alien.starts_with("HTTP/1.1 403"), "{alien}");
        // a server that starts over the same file gives the same layout to a page that loads
        let second = server(Some(Store::open(&file.0).unwrap()));
        assert_eq!(body(get(second, "/layout")), sent);
        // a server with no store has no layout and keeps none
        let bare = server(None);
        assert_eq!(body(get(bare, "/layout")), "");
        assert!(call(bare, "POST", "/layout", sent).starts_with("HTTP/1.1 503"));
    }

    #[test]
    fn an_agent_that_planned_when_the_server_stopped_is_failed_and_frees_its_tasks() {
        let file = store::TempDb::new("lost");
        let state = || {
            let none = no_start();
            let mut st = State::new(vec![src(P, DOC)], Some(PathBuf::from(HOME)), none);
            st.keep_in(Store::open(&file.0).unwrap()).unwrap();
            st
        };
        let run = |n: u64, state: RunState| Run {
            n,
            agent: "fake".into(),
            state,
            log: PathBuf::from(format!("/h/.tf/.agents/{n}.log")),
            note: String::new(),
            model: String::new(),
        };
        let p = Path::new(P);
        let mut st = state();
        st.runs.push(run(8, RunState::Planning));
        st.runs.push(run(9, RunState::Stopped));
        st.runs.push(run(10, RunState::Ready));
        st.runs.push(run(11, RunState::Implementing));
        assert_eq!(st.start(&[2], Some(p), Some(8)), Ok(1));
        assert_eq!(st.start(&[4], Some(p), Some(9)), Ok(2));
        assert_eq!(st.start(&[6], Some(p), Some(10)), Ok(3));
        assert_eq!(st.start(&[7], Some(p), Some(11)), Ok(4));
        st.persist();
        drop(st);
        // the server that followed the agent 8 is gone: nobody sees the end of its plan
        let st = state();
        let of = |n: u64| st.runs.iter().find(|r| r.n == n).unwrap();
        assert_eq!((of(8).state, of(8).note.as_str()), (RunState::Failed, LOST));
        assert_eq!((of(9).state, of(9).note.as_str()), (RunState::Stopped, ""));
        // a plan that waited has nobody to approve it; one that implements may still work
        assert_eq!(of(10).state, RunState::Failed);
        assert_eq!(
            (of(11).state, of(11).note.as_str()),
            (RunState::Stopped, UNSEEN)
        );
        let running: Vec<u64> = st
            .sessions
            .iter()
            .filter(|s| s.ended.is_none())
            .map(|s| s.id)
            .collect();
        assert_eq!(running, [2, 4], "the sessions of the lost agents ended");
        assert!(st.noplay(2).is_none(), "its task is free to play again");
        assert!(
            st.ends_from_the_page(2),
            "a stopped one is still ended from the page"
        );
        // what the start changed is in the file: a third server finds the same
        let third = state();
        assert_eq!((&third.sessions, &third.runs), (&st.sessions, &st.runs));
    }

    fn get(port: u16, path: &str) -> String {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(s, "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n").unwrap();
        let mut out = Vec::new();
        s.read_to_end(&mut out).unwrap();
        String::from_utf8_lossy(&out).into_owned()
    }

    #[test]
    fn a_plan_is_proposed_answered_and_committed_through_the_server_and_never_stored() {
        let port = server(vec![src(P, DOC)]);
        let graph = |port| get(port, "/graph?all=1");
        let add = "title: a proposal\ntag: ui\nafter: 2\n\ndescribed";
        assert!(
            call(port, "POST", "/plan/1/add", add).starts_with("HTTP/1.1 404"),
            "no session"
        );
        assert!(call_as(port, "POST", "/session", "2", &me()).starts_with("HTTP/1.1 200"));
        // with no page open the hook does not wait, and the question is there
        let ask = || call_as(port, "POST", "/hook", ASK, &me());
        assert!(call(port, "POST", "/plan/1/add", add).ends_with("\r\n\r\np1"));
        assert!(ask().ends_with("null"));
        assert!(call(port, "POST", "/plan/1/add", "no title: here").starts_with("HTTP/1.1 400"));
        let g = graph(port);
        assert!(g.contains("\"plans\":[{\"session\":1,\"proposals\":[{\"key\":\"p1\",\"title\":\"a proposal\",\"declined\":false"), "{g}");
        // the owner answers and declines on the page
        let page = format!("Origin: http://127.0.0.1:{port}\r\n");
        assert!(
            call_as(port, "POST", "/plan/1/answer", "q1 the second", &page)
                .starts_with("HTTP/1.1 200")
        );
        assert!(call_as(port, "POST", "/plan/1/decline", "p1", &page).starts_with("HTTP/1.1 200"));
        let plan = Plan::decode(
            call(port, "GET", "/plan/1", "")
                .split("\r\n\r\n")
                .nth(1)
                .unwrap(),
        );
        assert_eq!(plan.questions[0].answer.as_deref(), Some("the second"));
        assert!(plan.proposals[0].declined);
        // a page of another site changes nothing
        let foreign = format!("Origin: http://evil.example\r\n");
        assert!(
            call_as(port, "POST", "/plan/1/restore", "p1", &foreign).starts_with("HTTP/1.1 403")
        );
        // the commit: the plan is gone and the project is told which tasks were written
        let me = "Tf-Root: /h/dev/p\r\n";
        assert!(call_as(port, "POST", "/plan/1/committed", "55 56", me).starts_with("HTTP/1.1 200"));
        assert!(graph(port).contains("\"plans\":[]"));
        assert!(call_as(port, "GET", "/changes?since=0", "", me).ends_with("\r\n\r\n1\n55 56\n"));
        assert!(call_as(port, "GET", "/changes?since=1", "", me).ends_with("\r\n\r\n1\n\n"));
        // a plan that is discarded, and one that dies with its session
        ask();
        assert!(call(port, "DELETE", "/plan/1", "").starts_with("HTTP/1.1 200"));
        ask();
        assert!(call(port, "DELETE", "/session/1", "").starts_with("HTTP/1.1 200"));
        assert!(graph(port).contains("\"plans\":[]"));
    }

    #[test]
    fn the_answered_questions_stay_in_the_session_after_the_commit() {
        let doc = "## [todo] goal\n`1`\n\n## [todo] new\n`2`\n\n## [done] which?\n`7` `!question`\n\n## [done] old\n`8`\n";
        let port = server(vec![src(P, doc)]);
        let tasks = |port| {
            let g = get(port, "/graph?all=1");
            let g = g.split("\r\n\r\n").nth(1).unwrap();
            let g: serde_json::Value = serde_json::from_str(g).unwrap();
            let s = &g["sessions"][0];
            let of = s["tasks"].as_array().unwrap().iter();
            of.map(|t| (t["id"].as_u64().unwrap(), t["status"].clone()))
                .collect::<Vec<_>>()
        };
        assert!(call_as(port, "POST", "/session", "1", &me()).starts_with("HTTP/1.1 200"));
        call_as(port, "POST", "/plan/1/committed", "2 7 8", &me());
        // what the plan wrote is of the session at once: the task and the questions
        let wait = "pending";
        let all = [1, 2, 7, 8].map(|id| (id, wait.into()));
        assert_eq!(tasks(port), all);
        call_as(port, "POST", "/session", "1 2", &me());
        assert_eq!(tasks(port), all);
    }

    #[test]
    fn the_page_updates_tf_and_the_restart_waits_for_the_plans() {
        use std::os::unix::fs::PermissionsExt;
        let home = std::env::temp_dir().join(format!("tf-ui-update-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let bin = home.join(".tf/bin");
        std::fs::create_dir_all(&bin).unwrap();
        // it updates once the file `go` is there, fails with `bad`, and notes what else it is told
        let script = "#!/bin/sh\nif [ \"$1\" = update ]; then echo building; while [ ! -e go ]; do sleep 0.05; done; [ ! -e bad ]; exit; fi\necho \"$@\" > told\n";
        std::fs::write(bin.join("tf"), script).unwrap();
        let mode = std::fs::Permissions::from_mode(0o755);
        std::fs::set_permissions(bin.join("tf"), mode).unwrap();
        let repo = home.join("repo");
        let git = |args: &[&str]| {
            let who = ["-c", "user.name=t", "-c", "user.email=t@t"];
            let mut cmd = Command::new("git");
            cmd.arg("-C").arg(&repo).args(who).args(args);
            assert!(cmd.stdout(Stdio::null()).status().unwrap().success());
        };
        std::fs::create_dir_all(&repo).unwrap();
        std::env::set_var("TF_REPO", home.join("gone"));

        let port = server_of(vec![src(P, DOC)], &home, no_start());
        let click = |what: &str| call(port, "POST", what, "");
        assert!(get(port, "/graph").contains("\"state\":\"rest\""));
        assert!(get(port, "/graph").contains(&format!("\"now\":\"{}\"", version::text())));
        // nothing is updated before a check found another version, and a GET does nothing
        assert!(click("/update").starts_with("HTTP/1.1 409"));
        assert!(get(port, "/update/check").starts_with("HTTP/1.1 404"));
        assert!(click("/update/check").starts_with("HTTP/1.1 200"));
        until(port, "\"state\":\"failed\"");
        git(&["init", "-q"]);
        git(&["commit", "-q", "--allow-empty", "-m", "one"]);
        git(&["tag", "-a", "v9.8.7", "-m", "a release"]);
        std::env::set_var("TF_REPO", &repo);
        click("/update/check");
        until(port, "\"state\":\"newer\",\"note\":\"9.8.7\"");
        // a failed update leaves the server as it is, and is tried again from the check
        std::fs::write(home.join("bad"), "").unwrap();
        std::fs::write(home.join("go"), "").unwrap();
        click("/update");
        until(port, "the update failed, building");
        std::fs::remove_file(home.join("bad")).unwrap();
        std::fs::remove_file(home.join("go")).unwrap();
        click("/update/check");
        until(port, "\"state\":\"newer\"");
        // an agent plans: the update runs, and the restart waits for it
        call_as(port, "POST", "/hook", PROMPT, &me());
        assert!(click("/update").starts_with("HTTP/1.1 200"));
        until(port, "\"state\":\"updating\",\"note\":\"building\"");
        assert!(click("/update").starts_with("HTTP/1.1 409"));
        std::fs::write(home.join("go"), "").unwrap();
        until(port, "\"state\":\"installed\",\"note\":\"");
        thread::sleep(Duration::from_millis(800));
        assert!(!home.join("told").exists());
        // the plan is over
        call_as(port, "POST", "/hook", LEFT, &me());
        until(port, "\"state\":\"restarting\"");
        for _ in 0..100 {
            if home.join("told").exists() {
                break;
            }
            thread::sleep(Duration::from_millis(50));
        }
        let told = std::fs::read_to_string(home.join("told")).unwrap();
        assert_eq!(told, "ui restart --no-open\n");
        // `restart now` does not wait for the plan
        std::fs::remove_file(home.join("told")).unwrap();
        let port = server_of(vec![src(P, DOC)], &home, no_start());
        call(port, "POST", "/update/check", "");
        until(port, "\"state\":\"newer\"");
        call_as(port, "POST", "/hook", PROMPT, &me());
        assert!(call(port, "POST", "/update/restart", "").starts_with("HTTP/1.1 409"));
        call(port, "POST", "/update", "");
        until(port, "\"state\":\"installed\",\"note\":\"");
        assert!(call(port, "POST", "/update/restart", "").starts_with("HTTP/1.1 200"));
        for _ in 0..100 {
            if home.join("told").exists() {
                break;
            }
            thread::sleep(Duration::from_millis(50));
        }
        assert!(home.join("told").exists());
        std::env::remove_var("TF_REPO");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn an_agent_has_one_running_session_whatever_its_first_task() {
        let doc = "## [todo] a\n`1`\n\n## [todo] b\n`2`\n\n## [todo] c\n`3`\n\n## [done] which?\n`7` `!question`\n";
        let file = store::TempDb::new("one-session");
        let server = || {
            let store = Store::open(&file.0).unwrap();
            let none = no_start();
            server_over(vec![src(P, doc)], Path::new(HOME), none, Some(store))
        };
        let port = server();
        let graph = |port| -> serde_json::Value {
            let g = get(port, "/graph?all=1");
            serde_json::from_str(g.split("\r\n\r\n").nth(1).unwrap()).unwrap()
        };
        let of = |v: &serde_json::Value| -> Vec<(u64, Vec<u64>)> {
            let ids = |s: &serde_json::Value| {
                let tasks = s["tasks"].as_array().unwrap().iter();
                tasks.map(|t| t["id"].as_u64().unwrap()).collect()
            };
            let all = v.as_array().unwrap().iter();
            all.map(|s| (s["id"].as_u64().unwrap(), ids(s))).collect()
        };
        // it plans, its questions are answered and written, and it starts in another order
        call_as(port, "POST", "/session", "1 2", &me());
        call_as(port, "POST", "/plan/1/committed", "7", &me());
        call_as(port, "POST", "/plan/1/add", "title: later\n\n", &me());
        assert!(call_as(port, "POST", "/session", "2 1", &me()).ends_with("\r\n\r\n1"));
        let g = graph(port);
        assert_eq!(of(&g["sessions"]), [(1, vec![2, 1, 7])]);
        assert_eq!(of(&g["history"]), []);
        // its plan is there, and the agent needs no id to read it
        assert!(call_as(port, "GET", "/plan/-", "", &me()).contains("later"));
        // an agent that is another one has a session of its own
        let other = me().replace("d746a8bc", "e746a8bc");
        call_as(port, "POST", "/session", "3", &other);
        assert_eq!(of(&graph(port)["sessions"]).len(), 2);
        call_as(port, "DELETE", "/session/2", "", &other);
        // the next work of the agent shares no task with the last: that one is over
        assert!(call_as(port, "POST", "/session", "3", &me()).ends_with("\r\n\r\n3"));
        let g = graph(port);
        assert_eq!(of(&g["sessions"]), [(3, vec![3])]);
        assert_eq!(of(&g["history"]).len(), 2);
        // a deploy restarts the server: the session of a terminal runs on, and ends after it
        let next = server();
        assert_eq!(of(&graph(next)["sessions"]), [(3, vec![3])]);
        assert!(call_as(next, "DELETE", "/session/3", "", &me()).starts_with("HTTP/1.1 200"));
        assert_eq!(of(&graph(next)["sessions"]), []);
    }

    #[test]
    fn a_draft_is_reworked_in_the_plan_only() {
        let port = server(vec![src(P, "## [draft] raw\n`1`\n\n## [todo] open\n`2`\n")]);
        call(port, "POST", "/session", "1");
        let body =
            |id: u64| format!("task: {id}\ntype: bug\ntitle: clear\ntag: ui\nafter: 2\n\nwhat");
        assert!(call(port, "POST", "/plan/1/prepare", &body(1)).starts_with("HTTP/1.1 200"));
        assert!(call(port, "POST", "/plan/1/prepare", &body(2)).starts_with("HTTP/1.1 400"));
        assert!(call(port, "POST", "/plan/1/prepare", &body(9)).starts_with("HTTP/1.1 400"));
        let g = get(port, "/graph?all=1");
        let want = "\"drafts\":[{\"id\":1,\"title\":\"clear\",\"type\":\"bug\",\"tags\":[\"ui\"],\"after\":[\"2\"],\"before\":[],\"cause\":[],\"desc\":\"what\"}]";
        assert!(g.contains(want), "{g}");
        // the task itself is as the owner typed it, and so it is when the plan is forgotten
        assert!(g.contains("{\"id\":1,\"title\":\"raw\""), "{g}");
        call(port, "DELETE", "/plan/1", "");
        assert!(get(port, "/graph?all=1").contains("\"plans\":[]"));
    }

    const CLAUDE: &str = "d746a8bc-01a1-4548-94b5-e74de1e25e00";

    /// The headers of the Claude Code session `CLAUDE` in the project of `DOC`.
    fn me() -> String {
        format!("Tf-Root: /h/dev/p\r\nTf-Claude: {CLAUDE}\r\n")
    }

    /// A request of a hook that waits, on a thread of its own: its reply.
    fn hooked(port: u16, body: &'static str) -> thread::JoinHandle<String> {
        thread::spawn(move || {
            let said = plan_hook(port, "/hook", body, &me());
            said.split("\r\n\r\n").nth(1).unwrap_or("").to_string()
        })
    }

    /// The question of a plan how its session ends.
    const END_FIRST: &str = r#"{"hook_event_name":"PreToolUse","permission_mode":"plan","tool_name":"AskUserQuestion",
        "tool_input":{"questions":[{"question":"How does it end?","header":"End session","options":[{"label":"close"},{"label":"commit"}]}]}}"#;

    /// A request of a hook that waits. A plan that did not ask how the session ends is sent back: the
    /// question is asked and answered then, as an agent does, and the plan is sent again.
    fn plan_hook(port: u16, path: &str, body: &str, who: &str) -> String {
        let said = call_as(port, "POST", path, body, who);
        if !said.contains(r#"{"end":"missing"}"#) {
            return said;
        }
        let (at, of) = (path.to_string(), who.to_string());
        let asks = thread::spawn(move || call_as(port, "POST", &at, END_FIRST, &of));
        // with no page the hook does not wait, and the question is there with no answer
        while !asks.is_finished() {
            let g = get(port, "/graph");
            let g = g.split("\r\n\r\n").nth(1).unwrap();
            let g: serde_json::Value = serde_json::from_str(g).unwrap();
            let plans = g["plans"].as_array().unwrap().iter();
            for p in plans {
                let mut all = p["questions"].as_array().unwrap().iter();
                let open =
                    |q: &&serde_json::Value| q["header"] == "End session" && q["awaits"] == "page";
                if let Some(q) = all.find(open) {
                    let path = format!("/plan/{}/answer", p["session"]);
                    let key = q["key"].as_str().unwrap();
                    call(port, "POST", &path, &format!("{key} close"));
                }
            }
            thread::sleep(Duration::from_millis(5));
        }
        asks.join().unwrap();
        call_as(port, "POST", path, body, who)
    }

    /// An open page: it is connected as long as the stream lives.
    fn page(port: u16) -> TcpStream {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(s, "GET /events HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n").unwrap();
        s.read_exact(&mut [0u8; 16]).unwrap();
        s
    }

    const PROMPT: &str = r#"{"hook_event_name":"UserPromptSubmit","permission_mode":"plan"}"#;
    const LEFT: &str = r#"{"hook_event_name":"UserPromptSubmit","permission_mode":"default"}"#;
    const ASK: &str = r#"{"hook_event_name":"PreToolUse","permission_mode":"plan","tool_name":"AskUserQuestion",
        "tool_input":{"questions":[{"question":"Which db? (from ^7)","header":"DB","options":[{"label":"sqlite","description":"a file"},{"label":"none"}]},
        {"question":"Now? (from ^7)","options":[{"label":"yes"},{"label":"no"}]}]}}"#;
    const EXIT: &str = r#"{"hook_event_name":"PreToolUse","permission_mode":"plan","tool_name":"ExitPlanMode","tool_input":{"plan":"do it"}}"#;

    /// The id of the only session the page shows, and that session.
    fn shown(port: u16) -> (String, String) {
        let g = get(port, "/graph?all=1");
        let s = g.split("\"sessions\":[").nth(1).unwrap();
        let s = s.split("],\"history\"").next().unwrap().to_string();
        let id = s.strip_prefix("{\"id\":").unwrap_or("");
        let id = id.chars().take_while(char::is_ascii_digit).collect();
        (id, s)
    }

    #[test]
    fn a_session_with_nothing_left_of_its_plan_goes_at_the_end_of_the_turn() {
        const STOP: &str = r#"{"hook_event_name":"Stop","permission_mode":"plan"}"#;
        let port = server(vec![src(P, DOC)]);
        let say = |body: &str| call_as(port, "POST", "/hook", body, &me());
        say(PROMPT);
        let id = shown(port).0;
        // something of the plan is on the page: the session stays with it
        let add = "title: a proposal\n\n";
        assert!(call_as(port, "POST", "/plan/-/add", add, &me()).ends_with("p1"));
        say(STOP);
        assert_eq!(shown(port).0, id);
        // the owner dropped it
        assert!(call_as(port, "DELETE", "/plan/-", "", &me()).ends_with("ok"));
        assert_eq!(shown(port).0, id, "the turn goes on");
        say(STOP);
        assert_eq!(shown(port).0, "");
        assert!(get(port, "/graph?all=1").contains("\"history\":[]"));
        // a second end of a turn has nothing to end, and the next prompt plans again
        say(STOP);
        assert_eq!(shown(port).0, "");
        say(PROMPT);
        assert_eq!(shown(port).0, "2");
        // a session with tasks stays: only its agent ends it
        assert!(call_as(port, "POST", "/session", "2 4", &me()).ends_with("2"));
        say(STOP);
        assert_eq!(shown(port).0, "2");
    }

    #[test]
    fn a_session_in_plan_mode_shows_at_once_and_keeps_its_id_when_its_tasks_come() {
        let port = server(vec![src(P, DOC)]);
        call_as(port, "POST", "/hook", PROMPT, &me());
        let (id, s) = shown(port);
        assert_eq!(id, "1", "{s}");
        assert!(
            s.contains("\"mode\":\"planning\"") && s.contains(CLAUDE),
            "{s}"
        );
        // it is no work of tf yet: it takes no play
        // the agent proposes with no task; the card keeps its id when the tasks come
        let add = "title: a proposal\n\n";
        assert!(call_as(port, "POST", "/plan/-/add", add, &me()).ends_with("\r\n\r\np1"));
        let card = |port| {
            let g = get(port, "/graph?all=1");
            let c = g.split("\"card\":").nth(1).unwrap().to_string();
            c.split(',').next().unwrap().to_string()
        };
        let was = card(port);
        assert!(call_as(port, "POST", "/session", "2 4", &me()).ends_with("\r\n\r\n1"));
        let (id, s) = shown(port);
        assert_eq!(id, "1", "it keeps its id");
        assert!(s.contains("\"mode\":\"planning\""), "{s}");
        assert_eq!(card(port), was);
        // plan mode was left: a session with tasks works on
        call_as(port, "POST", "/hook", LEFT, &me());
        assert!(shown(port).1.contains("\"mode\":\"implementing\""));
    }

    #[test]
    fn an_own_session_without_a_plan_is_told_why() {
        let port = server(vec![src(P, DOC)]);
        for (method, path) in [
            ("GET", "/plan/-"),
            ("DELETE", "/plan/-"),
            ("POST", "/plan/-/saved"),
        ] {
            let r = call_as(port, method, path, "", &me());
            assert!(
                r.starts_with("HTTP/1.1 404") && r.ends_with(NO_OWN_PLAN),
                "{method} {path}: {r}"
            );
        }
        // a proposal makes the session, and then there is a plan to forget
        call_as(port, "POST", "/plan/-/add", "title: a proposal\n\n", &me());
        assert!(call_as(port, "DELETE", "/plan/-", "", &me()).starts_with("HTTP/1.1 200"));
    }

    #[test]
    fn a_session_that_leaves_plan_mode_with_nothing_goes() {
        let port = server(vec![src(P, DOC)]);
        for over in [LEFT, r#"{"hook_event_name":"SessionEnd"}"#] {
            call_as(port, "POST", "/hook", PROMPT, &me());
            assert!(!shown(port).0.is_empty());
            call_as(port, "POST", "/hook", over, &me());
            assert_eq!(shown(port).1, "");
        }
        // a session that never planned shows nothing
        call_as(port, "POST", "/hook", LEFT, &me());
        assert_eq!(shown(port).1, "");
        assert!(get(port, "/graph").contains("\"history\":[]"));
        // the page ends one too
        call_as(port, "POST", "/hook", PROMPT, &me());
        let origin = format!("Origin: http://127.0.0.1:{port}\r\n");
        let end = format!("/session/{}", shown(port).0);
        assert!(call_as(port, "DELETE", &end, "", &origin).starts_with("HTTP/1.1 200"));
        assert_eq!(shown(port).1, "");
    }

    #[test]
    fn the_questions_of_the_model_are_answered_on_the_page() {
        let port = server(vec![src(P, DOC)]);
        let _page = page(port);
        let hook = hooked(port, ASK);
        let g = until(port, "\"awaits\":\"page\"");
        assert!(
            g.contains("{\"label\":\"sqlite\",\"desc\":\"a file\"}"),
            "{g}"
        );
        let (id, _) = shown(port);
        let say = |what: &str, body: &str| {
            let said = call(port, "POST", &format!("/plan/{id}/{what}"), body);
            assert!(said.starts_with("HTTP/1.1 200"), "{what}: {said}");
        };
        say("answer", "q1 a file of my own");
        // the other question still waits, and so does the hook
        thread::sleep(Duration::from_millis(100));
        assert!(!hook.is_finished());
        say("answer", "q2 yes");
        let reply: serde_json::Value = serde_json::from_str(&hook.join().unwrap()).unwrap();
        assert_eq!(reply["answers"]["Which db? (from ^7)"], "a file of my own");
        assert_eq!(reply["answers"]["Now? (from ^7)"], "yes");
        // answered in the terminal instead: the page shows it when the tool is done
        let again: &str = r#"{"hook_event_name":"PreToolUse","permission_mode":"plan","tool_name":"AskUserQuestion",
            "tool_input":{"questions":[{"question":"More? ^7","options":[{"label":"yes"},{"label":"no"}]}]}}"#;
        let hook = hooked(port, again);
        until(port, "\"awaits\":\"page\"");
        say("terminal", "");
        assert_eq!(hook.join().unwrap(), "null");
        until(port, "\"awaits\":\"terminal\"");
        let done = r#"{"hook_event_name":"PostToolUse","tool_name":"AskUserQuestion","tool_response":{"answers":{"More? ^7":"no"}}}"#;
        call_as(port, "POST", "/hook", done, &me());
        assert!(!get(port, "/graph").contains("\"awaits\":\"terminal\""));
    }

    #[test]
    fn an_answer_changes_until_the_plan_is_approved_and_the_model_hears_of_it() {
        // a hook of a terminal and the host of a background agent are told the same
        for path in ["/hook", "/host"] {
            let port = server(vec![src(P, DOC)]);
            let _page = page(port);
            call_as(port, "POST", "/session", "2", &me());
            let asks = |body: &'static str| {
                thread::spawn(move || {
                    let said = plan_hook(port, path, body, &me());
                    said.split("\r\n\r\n").nth(1).unwrap_or("").to_string()
                })
            };
            let say = |body: &str| call(port, "POST", "/plan/1/answer", body);
            let ok = |body: &str| assert!(say(body).starts_with("HTTP/1.1 200"), "{body}");
            let waits = asks(ASK);
            until(port, "\"awaits\":\"page\"");
            // the first answer changes before the second is given: the model gets the last one only
            ok("q1 sqlite");
            ok("q1 none");
            ok("q2 yes");
            let got = waits.join().unwrap();
            assert!(
                got.contains(":\"none\"") && !got.contains("sqlite"),
                "{got}"
            );
            let g = get(port, "/graph");
            assert!(g.contains("\"change\":true,\"changed\":false"), "{g}");
            // the model plans on: its next call goes back, once
            ok("q1 sqlite");
            assert!(get(port, "/graph")
                .contains("\"answer\":\"sqlite\",\"change\":true,\"changed\":true"));
            let back = asks(EXIT).join().unwrap();
            assert_eq!(back, r#"{"changed":{"Which db? (from ^7)":"sqlite"}}"#);
            assert!(!get(port, "/graph").contains("\"changed\":true"));
            // back to the answer the model has: there is nothing to tell
            ok("q1 none");
            ok("q1 sqlite");
            assert!(!get(port, "/graph").contains("\"changed\":true"));
            // a plan that waits goes back at once
            let waits = asks(EXIT);
            until(port, "\"approve\":true");
            ok("q2 no");
            assert_eq!(
                waits.join().unwrap(),
                r#"{"changed":{"Now? (from ^7)":"no"}}"#
            );
            until(port, "\"mode\":\"planning\"");
            assert!(say("q2 ").starts_with("HTTP/1.1 400"));
            // after the approval the answers stand
            let waits = asks(EXIT);
            until(port, "\"approve\":true");
            call(port, "POST", "/plan/1/start", "");
            assert_eq!(waits.join().unwrap(), r#"{"start":true}"#);
            assert!(say("q2 yes").starts_with("HTTP/1.1 400"));
            let g = get(port, "/graph");
            assert!(g.contains("\"answer\":\"no\",\"change\":false"), "{g}");
        }
    }

    #[test]
    fn tasks_join_a_planning_until_it_is_approved_and_the_model_hears_of_them_once() {
        for path in ["/hook", "/host"] {
            let port = server(vec![src(P, DOC), src("/h/dev/q", "## [todo] else\n`70`\n")]);
            let _page = page(port);
            call_as(port, "POST", "/session", "2", &me());
            let asks = |body: &'static str| {
                thread::spawn(move || {
                    let said = plan_hook(port, path, body, &me());
                    said.split("\r\n\r\n").nth(1).unwrap_or("").to_string()
                })
            };
            let add = |body: &str| call(port, "POST", "/plan/1/include", body);
            let ok = |body: &str| {
                let said = add(body);
                assert!(said.starts_with("HTTP/1.1 200"), "{body}: {said}");
                said
            };
            // it does not plan yet
            let no = add("4");
            assert!(no.starts_with("HTTP/1.1 409"), "{no}");
            call_as(port, "POST", "/hook", PROMPT, &me());
            until(port, "\"adds\":\"warn\"");

            // it plans: its next call goes back, once
            let said = ok("4 1 2 70 99");
            for why in [
                "skipped 1: done",
                "skipped 2: the session has it already",
                "skipped 70: a task of another project",
                "skipped 99: no file has it",
            ] {
                assert!(said.contains(why), "{why}: {said}");
            }
            assert!(get(port, "/graph").contains("{\"id\":4,\"status\":\"pending\"}"));
            let back = asks(ASK).join().unwrap();
            assert_eq!(back, r#"{"added":[[4,"small"]],"given":{}}"#);

            // questions that wait go back at once, with the answer one of them has
            let waits = asks(ASK);
            until(port, "\"awaits\":\"page\"");
            call(port, "POST", "/plan/1/answer", "q1 sqlite");
            ok("5");
            assert_eq!(
                waits.join().unwrap(),
                r#"{"added":[[5,"end"]],"given":{"Which db? (from ^7)":"sqlite"}}"#
            );
            let g = get(port, "/graph");
            assert!(g.contains("Which db?") && !g.contains("Now?"), "{g}");

            // and so does a plan
            let waits = asks(EXIT);
            until(port, "\"approve\":true");
            until(port, "\"adds\":\"now\"");
            ok("7");
            assert_eq!(
                waits.join().unwrap(),
                r#"{"added":[[7,"big b"]],"given":{}}"#
            );
            until(port, "\"mode\":\"planning\"");

            // a task of another running session stays there
            let other = "Tf-Root: /h/dev/p\r\nTf-Claude: 0b0e8400-e29b-41d4-a716-446655440000\r\n";
            let said = call_as(port, "POST", "/session", "8", other);
            assert!(said.starts_with("HTTP/1.1 200"), "{said}");
            let no = add("8");
            assert!(
                no.starts_with("HTTP/1.1 409") && no.contains("running session 2"),
                "{no}"
            );

            // after the approval no task joins
            let waits = asks(EXIT);
            until(port, "\"approve\":true");
            call(port, "POST", "/plan/1/start", "");
            assert_eq!(waits.join().unwrap(), r#"{"start":true}"#);
            assert!(!get(port, "/graph").contains("\"adds\""));
            assert!(add("8").starts_with("HTTP/1.1 409"));
        }
    }

    #[test]
    fn a_task_joins_a_saved_plan_which_is_planned_again_with_it() {
        for (name, queued, on) in [("add-saved", false, false), ("add-queued", true, true)] {
            let script = "[ \"$1\" = agents ] && { echo '[]'; exit; }; echo \"$2 $6 $7 $8\" >> ../said; while [ ! -f ../go ]; do sleep 0.02; done";
            let (home, port) = disk(name, script);
            save_the_plan(&home, port, &exit_to_queue());
            let json = until(port, "\"adds\":\"now\"");
            let add = |body: &str| call(port, "POST", "/plan/1/include", body);
            // nothing can join, or its conversation is not there: the plan stays as it is
            for body in ["20", "10", "3\non"] {
                let no = add(body);
                assert!(no.starts_with("HTTP/1.1 409"), "{body}: {no}");
                assert!(get(port, "/graph?all=1").contains("\"saved\":{"), "{body}");
            }
            assert!(!json.contains("{\"id\":3,\"status\""), "{json}");
            if on {
                let logs = home.join(".claude/projects/x");
                std::fs::create_dir_all(&logs).unwrap();
                let said = format!("{{\"cwd\":\"{}\"}}\n", home.join("dev/a").display());
                std::fs::write(logs.join(format!("{CLAUDE}.jsonl")), said).unwrap();
                until(port, "\"takes\":true");
            }
            if queued {
                // no implementation starts before the task is added: another session holds the repository
                let who = format!(
                    "Tf-Root: {}\r\nTf-Claude: 0b0e8400-e29b-41d4-a716-446655440000\r\n",
                    home.join("dev/a").display()
                );
                let md = home.join("dev/a/.tf/tf.md");
                let text = std::fs::read_to_string(&md).unwrap() + "\n## [todo] a six\n`60`\n";
                std::fs::write(&md, text).unwrap();
                until(port, "a six");
                let said = call_as(port, "POST", "/session", "60", &who);
                assert!(said.ends_with("\r\n\r\n2"), "{said}");
                call_as(port, "POST", "/session/2/update", "60 working", &who);
                let said = call(port, "POST", "/plan/1/enqueue", "on");
                assert!(said.starts_with("HTTP/1.1 200"), "{said}");
            }
            let said = add(if on { "3\non" } else { "3" });
            assert!(said.contains("started claude"), "{said}");
            let json = until(port, "\"state\":\"planning\"");
            assert!(!json.contains("\"saved\":{"), "{json}");
            let id = if on { 1 } else { 2 };
            let s = whole_session(&json, id);
            assert!(s.contains("\"state\":\"planning\""), "{s}");
            std::fs::write(home.join("dev/go"), "").unwrap();
            until(port, "\"state\":\"stopped\"");
            let said = std::fs::read_to_string(home.join("dev/said")).unwrap();
            let first = said.lines().next().unwrap();
            assert!(first.starts_with("/tf -t 10 7 "), "{first}");
            assert!(first.contains(" 3 "), "{first}");
            assert_eq!(first.contains(&format!("--resume {CLAUDE}")), on, "{first}");
            std::fs::remove_dir_all(home).unwrap();
        }
    }

    #[test]
    fn a_task_joins_a_grooming_and_has_a_call_of_its_own() {
        let (home, port) = groomer("groom-add");
        std::fs::write(home.join("dev/go"), "").unwrap();
        let post = |path: &str, body: &str| call(port, "POST", path, body);
        post("/grooming", "30");
        until(port, "\"state\":\"ready\"");
        until(port, "\"adds\":\"groom\"");
        // an open task is groomed again with words only, and one that is done not at all
        let no = post("/plan/1/include", "10 50");
        assert!(
            no.starts_with("HTTP/1.1 409") && no.contains("skipped 10: todo"),
            "{no}"
        );
        let said = post("/plan/1/include", "40 10");
        assert!(
            said.starts_with("HTTP/1.1 200") && said.contains("skipped 10"),
            "{said}"
        );
        let json = until_times(port, "\"state\":\"ready\"", 2);
        assert!(json.contains("\"sessions\":[{\"id\":1,"), "{json}");
        assert!(
            json.contains(
                "\"tasks\":[{\"id\":30,\"status\":\"pending\"},{\"id\":40,\"status\":\"pending\"}]"
            ),
            "{json}"
        );
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn the_plan_is_approved_or_kept_on_the_page() {
        let port = server(vec![src(P, DOC)]);
        let _page = page(port);
        call_as(port, "POST", "/session", "2", &me());
        assert!(call(port, "POST", "/plan/1/start", "").starts_with("HTTP/1.1 400"));
        // the permission request of the plan is allowed only after an approval on the page
        const PERMIT: &str = r#"{"hook_event_name":"PermissionRequest","permission_mode":"plan","tool_name":"ExitPlanMode","tool_input":{"plan":"do it"}}"#;
        let permit = || hooked(port, PERMIT).join().unwrap();
        assert_eq!(permit(), "null");
        let hook = hooked(port, EXIT);
        let g = until(port, "\"approve\":true");
        assert!(
            g.contains("\"mode\":\"plan ready\"") && g.contains("\"plan\":\"do it\""),
            "{g}"
        );
        call(port, "POST", "/plan/1/keep", "make it smaller");
        assert_eq!(hook.join().unwrap(), r#"{"keep":"make it smaller"}"#);
        until(port, "\"mode\":\"planning\"");
        assert_eq!(permit(), "null");
        let hook = hooked(port, EXIT);
        until(port, "\"approve\":true");
        // a page of another site approves nothing
        let foreign = "Origin: http://evil.example\r\n";
        assert!(call_as(port, "POST", "/plan/1/start", "", foreign).starts_with("HTTP/1.1 403"));
        call(port, "POST", "/plan/1/start", "");
        assert_eq!(hook.join().unwrap(), r#"{"start":true}"#);
        assert!(shown(port).1.contains("\"mode\":\"implementing\""));
        assert_eq!(permit(), r#"{"start":true}"#);
        // the next plan is another one: the terminal asks for it
        let hook = hooked(port, EXIT);
        until(port, "\"approve\":true");
        assert_eq!(permit(), "null");
        call(port, "POST", "/plan/1/terminal", "");
        assert_eq!(hook.join().unwrap(), "null");
        assert_eq!(permit(), "null");
    }

    #[test]
    fn with_no_page_or_no_session_the_terminal_asks() {
        let port = server(vec![src(P, DOC)]);
        // no page is open: at once
        assert_eq!(hooked(port, EXIT).join().unwrap(), "null");
        assert!(shown(port).1.contains("\"mode\":\"plan ready\""));
        assert!(shown(port).1.contains("\"approve\":false"));
        call_as(port, "POST", "/hook", LEFT, &me());
        // a page is open, but the session is neither in plan mode nor on it
        let _page = page(port);
        let ask = r#"{"hook_event_name":"PreToolUse","permission_mode":"default","tool_name":"AskUserQuestion",
            "tool_input":{"questions":[{"question":"More?","options":[{"label":"yes"}]}]}}"#;
        assert_eq!(hooked(port, ask).join().unwrap(), "null");
        assert_eq!(shown(port).1, "");
        // the owner stopped the tool call in the terminal: its questions go
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        let head = format!(
            "Host: 127.0.0.1:{port}\r\n{}Content-Length: {}",
            me(),
            ASK.len()
        );
        write!(s, "POST /hook HTTP/1.1\r\n{head}\r\n\r\n{ASK}").unwrap();
        until(port, "\"awaits\":\"page\"");
        drop(s);
        until(port, "\"plans\":[]");
    }

    #[test]
    fn an_agent_names_its_own_session_with_a_dash_from_the_planning_to_the_end() {
        let port = server(vec![src(P, DOC)]);
        let ask = |method: &str, path: &str, body: &str, who: &str| {
            let said = call_as(port, method, path, body, who);
            let ok = said.starts_with("HTTP/1.1 200");
            (ok, said.rsplit("\r\n\r\n").next().unwrap().to_string())
        };
        let mine = |method: &str, path: &str, body: &str| ask(method, path, body, &me());
        // nothing runs for this conversation yet
        assert_eq!(
            mine("DELETE", "/session/-", ""),
            (false, NO_OWN_SESSION.into())
        );
        call_as(port, "POST", "/hook", PROMPT, &me());
        assert_eq!(shown(port).0, "1");
        assert_eq!(mine("POST", "/session", "2 4"), (true, "1".into()));
        // the session of another agent has the next id, and `-` never means it
        let other = me().replace("d746a8bc", "e746a8bc");
        assert_eq!(ask("POST", "/session", "8", &other), (true, "2".into()));
        assert!(mine("POST", "/session/-/update", "4 working").0);
        assert!(get(port, "/graph").contains("{\"id\":4,\"status\":\"working\"}"));
        call_as(port, "POST", "/hook", LEFT, &me());
        // it has no steps, which is said of the session 1
        assert!(!mine("POST", "/session/-/step", "1").0);
        assert!(mine("POST", "/session/-/finalize", "").0);
        assert!(
            !mine("POST", "/session/2/update", "8 working").0,
            "of another agent"
        );
        assert!(mine("DELETE", "/session/-", "").0);
        assert_eq!(shown(port).0, "2", "the other one runs on");
        // a request that says no conversation has no session of its own
        assert_eq!(ask("DELETE", "/session/-", "", "").1, NO_OWN_SESSION);
        // the same task again, by another agent: a new session, with an id nobody had
        let third = me().replace("d746a8bc", "f746a8bc");
        assert_eq!(ask("POST", "/session", "2", &third), (true, "3".into()));
    }

    #[test]
    fn sessions_start_update_and_end_through_the_server() {
        let port = server(vec![src(P, DOC)]);
        let sessions = |port| {
            get(port, "/graph?all=1")
                .split("\"sessions\":")
                .nth(1)
                .unwrap()
                .to_string()
        };

        assert!(call(port, "POST", "/session", "x").starts_with("HTTP/1.1 400"));
        assert!(
            call(port, "POST", "/session", "99").starts_with("HTTP/1.1 400"),
            "no known task"
        );
        assert!(call(port, "POST", "/session", "2 4 99 2").ends_with("\r\n\r\n1"));
        assert!(
            sessions(port).contains("\"root\":\"dev/p\",\"at\":"),
            "with no header the session is of the project of its first task"
        );
        assert!(sessions(port).contains(
            "\"tasks\":[{\"id\":2,\"status\":\"pending\"},{\"id\":4,\"status\":\"pending\"}]"
        ));
        assert!(call(port, "POST", "/session/1/update", "4 working").starts_with("HTTP/1.1 200"));
        let no = call(port, "POST", "/session/1/update", "add 5");
        assert!(no.starts_with("HTTP/1.1 409") && no.contains("is not of the session 1"));
        call(port, "POST", "/plan/1/committed", "5");
        assert!(call(port, "POST", "/session/1/update", "add 99").starts_with("HTTP/1.1 400"));
        assert!(
            call(port, "POST", "/session/1/update", "8 done").starts_with("HTTP/1.1 400"),
            "not in the session"
        );
        assert!(call(port, "POST", "/session/1/update", "4 odd").starts_with("HTTP/1.1 400"));
        assert!(call(port, "POST", "/session/9/update", "4 done").starts_with("HTTP/1.1 404"));
        let now = sessions(port);
        assert!(
            now.contains("{\"id\":4,\"status\":\"working\"},{\"id\":5,\"status\":\"pending\"}"),
            "{now}"
        );
        assert!(now.ends_with("\"planned\":[]}"), "{now}");
        assert!(call(port, "DELETE", "/session/1", "").starts_with("HTTP/1.1 200"));
        assert!(call(port, "DELETE", "/session/1", "").starts_with("HTTP/1.1 404"));
        let ended = sessions(port);
        assert!(
            ended.starts_with("[],\"history\":[{\"id\":1,\"root\":\"dev/p\",\"at\":"),
            "{ended}"
        );
        assert!(ended.contains(",\"ended\":"));
        assert!(
            call(port, "POST", "/session/1/update", "4 done").starts_with("HTTP/1.1 404"),
            "ended is not running"
        );
        // the same task starts again: it runs in a new session, with another id
        assert!(call(port, "POST", "/session", "2").ends_with("\r\n\r\n2"));
        assert!(sessions(port).ends_with("\"planned\":[]}"));
    }

    #[test]
    fn sessions_of_two_projects_run_side_by_side_each_with_its_picks() {
        let (a, b) = ("/h/dev/a", "/h/dev/b");
        let port = server(world());
        assert!(call_as(port, "POST", "/session", "10", a).ends_with("\r\n\r\n1"));
        // an agent of `b` may work a task of `a`: the session is of the project the agent is in
        assert!(call_as(port, "POST", "/session", "20 7", b).ends_with("\r\n\r\n2"));
        let json = get(port, "/graph?all=1");
        assert!(json.contains("{\"id\":1,\"root\":\"dev/a\","), "{json}");
        assert!(json.contains("{\"id\":2,\"root\":\"dev/b\","), "{json}");
        assert!(json.ends_with("\"planned\":[]}"), "{json}");
        // the picks of the page go to the agent of the project they live in
        assert!(call(port, "POST", "/pick", "7 20 100 99").starts_with("HTTP/1.1 200"));
        assert!(call(port, "GET", "/pick", "").ends_with("\r\n\r\n7\n20\n100\n"));
        assert!(call_as(port, "GET", "/pick", "", a).ends_with("\r\n\r\n7\n"));
        assert!(call_as(port, "GET", "/pick", "", b).ends_with("\r\n\r\n20\n"));
        assert!(call_as(port, "GET", "/pick", "", HOME).ends_with("\r\n\r\n100\n"));
        // the end of the session of `a` clears its picks only, and `b` goes on
        assert!(call(port, "DELETE", "/session/1", "").starts_with("HTTP/1.1 200"));
        assert!(call(port, "GET", "/pick", "").ends_with("\r\n\r\n20\n100\n"));
        assert!(get(port, "/graph").ends_with("\"planned\":[]}"));
        // a session that starts takes its picks with it
        assert!(call_as(port, "POST", "/session", "100", HOME).ends_with("\r\n\r\n3"));
        assert!(call(port, "GET", "/pick", "").ends_with("\r\n\r\n20\n"));
    }

    #[test]
    fn a_play_takes_only_the_open_tasks() {
        // of the pics only the open ones are played: the set `tf -t` takes
        for kind in [Kind::Task, Kind::Bug, Kind::Question] {
            for pic in [Pic::Draft, Pic::Todo] {
                assert_eq!(NoPlay::of(pic, kind, 1, &[], &[]), None, "{pic:?}");
            }
            for pic in [Pic::Backlog, Pic::Done, Pic::Rip] {
                let why = NoPlay::of(pic, kind, 1, &[], &[]).unwrap();
                assert_eq!((why, why.locked()), (NoPlay::Pic(pic), false));
            }
        }
        let job = NoPlay::of(Pic::Todo, Kind::Job, 1, &[], &[]).unwrap();
        assert_eq!((job, job.locked()), (NoPlay::Job, false));
        assert_eq!(
            NoPlay::Pic(Pic::Rip).text(),
            "rip: only an open task is played"
        );
        let port = server(world());
        // the graph says it for the page, with the reason; `20` is done, `21` is open
        let json = get(port, "/graph?all=1");
        let done = "\"noplay\":\"done: only an open task is played\",\"locked\":false}";
        assert!(whole(&json, 20).ends_with(done), "{json}");
        assert!(whole(&json, 21).ends_with("\"noplay\":\"\",\"locked\":false,\"groom\":true}"));
        // a click on closed tasks only plays nothing, and says why
        let r = call(port, "POST", "/play", "20");
        assert!(r.starts_with("HTTP/1.1 409"), "{r}");
        assert!(r.ends_with("no task to play\nskipped 20: done: only an open task is played\n"));
        // what is no play: no ids, only unknown ones, and a request that asks for one
        assert!(call(port, "POST", "/play", "x").starts_with("HTTP/1.1 400"));
        assert!(call(port, "POST", "/play", "99").starts_with("HTTP/1.1 400"));
        assert!(call(port, "GET", "/play", "").starts_with("HTTP/1.1 405"));
        // of a multiselect the playable ones go, to an agent in each project, and the others are named
        let (home, port) = desk("multiselect", FAKE);
        call(port, "POST", "/session", "7");
        let r = call(port, "POST", "/play", "20 7 10 20 99");
        assert!(r.starts_with("HTTP/1.1 200"), "{r}");
        assert!(
            r.ends_with(
                "session 2\nsession 3\ndev/b: started claude\ndev/a: started claude\nskipped 7: locked: a task of the running session 1\n"
            ),
            "{r}"
        );
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn a_task_an_agent_has_is_locked_until_the_session_ends() {
        let a = "/h/dev/a";
        let port = server(world());
        let locked = |id: u64, why: &str| {
            let json = get(port, "/graph?all=1");
            let end = match why {
                "" => "\"noplay\":\"\",\"locked\":false,\"groom\":true}".to_string(),
                why => format!("\"noplay\":\"locked: {why}\",\"locked\":true}}"),
            };
            assert!(whole(&json, id).ends_with(&end), "{id}: {json}");
        };
        call_as(port, "POST", "/session", "11 7", a);
        // the tasks of a running session have no play
        locked(11, "a task of the running session 1");
        locked(7, "a task of the running session 1");
        locked(10, "");
        let r = call(port, "POST", "/play", "7 11");
        assert!(r.starts_with("HTTP/1.1 409"), "{r}");
        assert!(r.ends_with(
            "no task to play\nskipped 7: locked: a task of the running session 1\nskipped 11: locked: a task of the running session 1\n"
        ));
        // a task the session grows by is locked with the others
        call_as(port, "POST", "/plan/1/committed", "10", a);
        locked(10, "a task of the running session 1");
        // the end of the session frees them all
        assert!(call(port, "DELETE", "/session/1", "").starts_with("HTTP/1.1 200"));
        for id in [7, 10, 11] {
            locked(id, "");
        }
    }

    #[test]
    fn the_page_ends_only_an_agent_that_does_not_work_and_nobody_resumed() {
        let (home, port) = desk("end", FAKE);
        let page = |root: &str| format!("Tf-Root: {root}\r\nOrigin: http://127.0.0.1:{port}\r\n");
        let (a, b) = (
            home.join("dev/a").to_string_lossy().into_owned(),
            home.join("dev/b").to_string_lossy().into_owned(),
        );
        // an agent the server started: while it plans the page cannot end its session
        assert!(call(port, "POST", "/play", "10").ends_with("dev/a: started claude\n"));
        let r = call_as(port, "DELETE", "/session/1", "", &page(&a));
        assert!(
            r.starts_with("HTTP/1.1 409") && r.contains("the page ends only"),
            "{r}"
        );
        // the session of an agent in a terminal is never ended by the page; the cli ends it
        assert!(call_as(port, "POST", "/session", "20", &b).ends_with("\r\n\r\n2"));
        let r = call_as(port, "DELETE", "/session/2", "", &page(&b));
        assert!(r.starts_with("HTTP/1.1 409"), "{r}");
        assert!(call_as(port, "DELETE", "/session/2", "", &b).starts_with("HTTP/1.1 200"));
        // it ended and nobody resumed it: the graph says the page may end it, and it does
        let json = until(port, "\"state\":\"stopped\"");
        assert!(json.contains("{\"id\":1,\"root\":\"dev/a\"") && json.contains(",\"ends\":true,"));
        // nobody works its task: a play goes on in it
        assert!(whole(&json, 10).contains("\"locked\":false"), "{json}");
        assert!(json.contains("\"next\":\"plan\""), "{json}");
        let r = call_as(port, "DELETE", "/session/1", "", &page(&a));
        assert!(r.starts_with("HTTP/1.1 200"), "{r}");
        let json = get(port, "/graph?all=1");
        assert!(
            json.contains("\"sessions\":[],\"history\":[{\"id\":1,"),
            "{json}"
        );
        assert!(!whole_session(&json, 1).contains("\"ends\":true"), "{json}");
        assert!(whole(&json, 10).contains("\"noplay\":\"\",\"locked\":false,\"groom\":true"));
        // a resumed one is the session of an agent that works: the page does not end it
        assert!(call(port, "POST", "/play", "7").ends_with("dev/a: started claude\n"));
        // the one of the history stopped before
        let json = until_times(port, "\"state\":\"stopped\"", 2);
        let n = json.split("\"sessions\":[").nth(1).unwrap();
        let n = n.split("/.tf/.agents/").nth(1).unwrap();
        let n: u64 = n.split('.').next().unwrap().parse().unwrap();
        let said = format!("Tf-Root: {a}\r\nTf-Run: {n}\r\n");
        assert!(call_as(port, "POST", "/session", "7", &said).ends_with("\r\n\r\n3"));
        let json = get(port, "/graph?all=1");
        assert!(
            json.contains("\"state\":\"resumed\"")
                && !whole_session(&json, 3).contains("\"ends\":true")
        );
        let r = call_as(port, "DELETE", "/session/3", "", &page(&a));
        assert!(r.starts_with("HTTP/1.1 409"), "{r}");
        std::fs::remove_dir_all(home).unwrap();
    }

    /// A folder in `home` with an executable `claude`, whose body is `script`.
    fn fake_claude(home: &Path, script: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let bin = home.join("my bin");
        std::fs::create_dir_all(&bin).unwrap();
        let file = bin.join("claude");
        // a script that waits for a file ends when its test took the folder away, and not never
        let there = home.join("my bin");
        let there = there.display();
        let ends = format!("sleep() {{ [ -d '{there}' ] || exit 1; command sleep \"$@\"; }}");
        std::fs::write(&file, format!("#!/bin/sh\n{ends}\n{script}\n")).unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
        bin
    }

    /// A home with the projects `dev/a` (task 10, blocked by 20, and tasks 7 and 3) and `dev/b` (task 20)
    /// on the disk, and a server over them whose `claude` is the script `script`. Returns the home and
    /// the port.
    fn desk(name: &str, script: &str) -> (PathBuf, u16) {
        let home = std::env::temp_dir().join(format!("tf-ui-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let home = {
            std::fs::create_dir_all(home.join(".tf")).unwrap();
            std::fs::create_dir_all(home.join("dev/a")).unwrap();
            std::fs::create_dir_all(home.join("dev/b")).unwrap();
            home.canonicalize().unwrap()
        };
        let at = |p: &str| home.join(p).to_string_lossy().into_owned();
        let sources = vec![
            src(
                &at("dev/a"),
                "## [todo] a one\n`10`\\\n`<20`\n\n## [todo] a seven\n`7`\n\n## [todo] a three\n`3`\n"),
            src(&at("dev/b"), "## [todo] b one\n`20`\n"),
        ];
        // `claude` is a script in a folder that comes first on the `PATH` of the agent
        let bin = fake_claude(&home, script);
        let starter = Start {
            path: Some(format!("{}:/usr/bin:/bin", bin.display())),
            hooks: false,
            ..Start::inherit(home.join(".tf").join(".agents"))
        };
        let port = server_of(sources, &home, starter);
        (home, port)
    }

    /// Waits until the graph holds `text`; the graph, or a panic after thirty seconds: a machine that is busy
    /// with all the tests needs several for one start of a script.
    fn until(port: u16, text: &str) -> String {
        until_times(port, text, 1)
    }

    /// The graph, once it holds `text` at least `times` times.
    fn until_times(port: u16, text: &str, times: usize) -> String {
        for _ in 0..1500 {
            let json = get(port, "/graph?all=1");
            if json.matches(text).count() >= times {
                return json;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!(
            "the graph never held {text} {times} times: {}",
            get(port, "/graph?all=1")
        );
    }

    const FAKE: &str = "echo \"args $*\"; echo \"as $TF_AGENT run $TF_AGENT_RUN in $(basename \"$PWD\")\"; sleep 0.4";

    #[test]
    fn a_play_starts_an_agent_and_gives_the_line_that_resumes_it() {
        let (home, port) = desk("start", FAKE);
        // the agent is started in the project of the tasks, on them
        let r = call(port, "POST", "/play", "10 99");
        assert!(
            r.starts_with("HTTP/1.1 200") && r.ends_with("dev/a: started claude\n"),
            "{r}"
        );
        // it has a session at once, and plans; the server named the session, so the line is known
        let json = until(port, "\"state\":\"planning\"");
        assert!(
            json.contains("\"sessions\":[{\"id\":1,\"root\":\"dev/a\""),
            "{json}"
        );
        // the session is the one the server named: the id and the line are the same one
        let of = json.split("\"claude\":\"").nth(1).unwrap();
        let named = of.split('"').next().unwrap().to_string();
        let line = format!("\"claude\":\"{named}\",\"resume\":\"tf resume {named}\"");
        assert!(json.contains(&line), "{json}");
        // a play that comes while it plans starts an agent of its own, in the project as in another
        let r = call(port, "POST", "/play", "7 20");
        assert!(
            r.ends_with("dev/a: started claude\ndev/b: started claude\n"),
            "{r}"
        );
        // the process ended with no approved plan: the session is there for the owner to resume
        // (all three of them: only an agent that ended can be resumed)
        let json = until_times(port, "\"name\":\"claude\",\"state\":\"stopped\"", 3);
        assert!(json.contains(NO_PLAN), "{json}");
        assert!(json.contains("\"log\":\"~/.tf/.agents/"), "{json}");
        let logs = home.join(".tf").join(".agents");
        let mut said: Vec<String> = std::fs::read_dir(&logs)
            .unwrap()
            .map(|f| std::fs::read_to_string(f.unwrap().path()).unwrap())
            .collect();
        said.sort();
        assert_eq!(said.len(), 3);
        // the agent was started with the number of its run
        let n = said[0].split_once("as claude run ").unwrap().1;
        let n = n.split(' ').next().unwrap().to_string();
        assert!(said[0].contains(
            "args -p /tf -t 10 --model claude-opus-5-6 --permission-mode plan --session-id "
        ));
        assert!(said[0].contains(&format!("as claude run {n} in a\n")));
        assert!(said[2].contains("-t 7 ") && said[2].ends_with(" in a\n"));
        assert!(said[1].contains("-t 20 ") && said[1].ends_with(" in b\n"));
        // the owner resumes it: the session says its number (`Tf-Run`) and starts. It is
        // the session the server registered, resumed
        let a = home.join("dev/a").to_string_lossy().into_owned();
        let said = format!("Tf-Root: {a}\r\nTf-Run: {n}\r\n");
        assert!(call_as(port, "POST", "/session", "10", &said).ends_with("\r\n\r\n1"));
        let json = get(port, "/graph");
        // it said no Claude session of its own: the one the server named stays
        assert!(json.contains(&format!("\"claude\":\"{named}\"")), "{json}");
        // one that says its session (a bad one is no session) replaces it
        let u = "d746a8bc-01a1-4548-94b5-e74de1e25e00";
        let bad = format!("{said}Tf-Claude: nope\r\n");
        call_as(port, "POST", "/session", "10", &bad);
        assert!(get(port, "/graph").contains(&named));
        let own = format!("{said}Tf-Claude: {u}\r\n");
        call_as(port, "POST", "/session", "10", &own);
        let json = get(port, "/graph");
        assert!(
            json.contains(&format!("\"claude\":\"{u}\",\"resume\":\"tf resume {u}\"")),
            "{json}"
        );
        assert!(json.contains("{\"id\":1,\"root\":\"dev/a\""), "{json}");
        assert!(
            json.contains("\"name\":\"claude\",\"state\":\"resumed\""),
            "{json}"
        );
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn an_agent_in_the_background_asks_and_waits_for_the_approval_on_the_page() {
        // it works until its folder has the file `go`
        let (home, port) = desk(
            "host",
            "while [ ! -f go ]; do sleep 0.02; done; sleep 0.1; exit $(cat go)",
        );
        let a = home.join("dev/a").to_string_lossy().into_owned();
        let play = || {
            let _ = std::fs::remove_file(home.join("dev/a/go"));
            assert!(call(port, "POST", "/play", "10").ends_with("started claude\n"));
            let json = until(port, "\"state\":\"planning\"");
            let of = json.split("\"claude\":\"").nth(1).unwrap();
            of.split('"').next().unwrap().to_string()
        };
        let host = |claude: &str, body: &'static str| {
            let who = format!("Tf-Root: {a}\r\nTf-Claude: {claude}\r\n");
            thread::spawn(move || {
                let said = plan_hook(port, "/host", body, &who);
                said.split("\r\n\r\n").nth(1).unwrap_or("").to_string()
            })
        };
        let say = |id: u64, what: &str, body: &str| {
            let said = call(port, "POST", &format!("/plan/{id}/{what}"), body);
            assert!(said.starts_with("HTTP/1.1 200"), "{what}: {said}");
        };
        // no page is open: a hook would give up at once, the host waits
        let claude = play();
        let waits = host(&claude, ASK);
        until(port, "\"awaits\":\"page\"");
        thread::sleep(Duration::from_millis(1200));
        assert!(!waits.is_finished());
        say(1, "answer", "q1 sqlite");
        say(1, "answer", "q2 my own");
        assert!(waits
            .join()
            .unwrap()
            .contains("\"Now? (from ^7)\":\"my own\""));
        // the plan waits, is refused, waits again and is approved
        let waits = host(&claude, EXIT);
        let json = until(port, "\"state\":\"plan ready\"");
        assert!(
            json.contains("\"approve\":true,\"plan\":\"do it\""),
            "{json}"
        );
        say(1, "keep", "smaller");
        assert_eq!(waits.join().unwrap(), r#"{"keep":"smaller"}"#);
        until(port, "\"state\":\"planning\"");
        let waits = host(&claude, EXIT);
        until(port, "\"state\":\"plan ready\"");
        say(1, "start", "");
        assert_eq!(waits.join().unwrap(), r#"{"start":true}"#);
        let json = until(port, "\"state\":\"implementing\"");
        assert!(!json.contains("\"ends\":true"), "{json}");
        std::fs::write(home.join("dev/a/go"), "").unwrap();
        until(port, "\"state\":\"done\"");
        assert!(call(port, "DELETE", "/session/1", "").starts_with("HTTP/1.1 200"));
        // the owner goes on in a terminal instead: the agent is told to end
        let claude = play();
        let waits = host(&claude, EXIT);
        until(port, "\"state\":\"plan ready\"");
        say(2, "terminal", "");
        assert_eq!(waits.join().unwrap(), "null");
        // its last hook is no word of a resumed session, and its error is no failure
        let json = get(port, "/graph?all=1");
        let n = json.split("/.tf/.agents/").last().unwrap();
        let n = n.split('.').next().unwrap();
        let who = format!("Tf-Root: {a}\r\nTf-Claude: {claude}\r\nTf-Run: {n}\r\n");
        call_as(
            port,
            "POST",
            "/hook",
            r#"{"hook_event_name":"SessionEnd"}"#,
            &who,
        );
        std::fs::write(home.join("dev/a/go"), "1").unwrap();
        let json = until(port, "\"state\":\"stopped\"");
        assert!(
            json.contains(IN_TERMINAL) && json.contains("\"ends\":true"),
            "{json}"
        );
        // the owner resumed it
        call_as(port, "POST", "/hook", PROMPT, &who);
        until(port, "\"state\":\"resumed\"");
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn a_question_is_of_the_plan_whoever_asks_it_while_the_agent_plans() {
        // the host of a background agent does not know the mode (`tf host`)
        const HOSTED: &str = r#"{"hook_event_name":"PreToolUse","permission_mode":"default","tool_name":"AskUserQuestion",
            "tool_input":{"questions":[{"question":"Which? (from ^7)","options":[{"label":"this"}]}]}}"#;
        let port = server(vec![src(P, DOC)]);
        call_as(port, "POST", "/session", "2", &me());
        let planned = |answer: &str| {
            let waits = thread::spawn(move || call_as(port, "POST", "/host", HOSTED, &me()));
            until(port, "\"awaits\":\"page\"");
            let plan = call_as(port, "GET", "/plan/1", "", &me());
            let plan = Plan::decode(plan.split("\r\n\r\n").nth(1).unwrap());
            let q = plan.questions.last().unwrap();
            let said = format!("{} {answer}", q.key);
            assert!(call(port, "POST", "/plan/1/answer", &said).starts_with("HTTP/1.1 200"));
            waits.join().unwrap();
            q.planned
        };
        call_as(port, "POST", "/hook", PROMPT, &me());
        assert!(planned("this"));
        // the plan was approved: what is asked now is about the session
        let approved = r#"{"hook_event_name":"PostToolUse","tool_name":"ExitPlanMode"}"#;
        call_as(port, "POST", "/hook", approved, &me());
        assert!(!planned("that"));
    }

    #[test]
    fn a_question_of_a_plan_with_no_known_cause_goes_back_to_the_model() {
        let port = server(vec![src(P, DOC)]);
        let ask = |path: &str, mode: &str, header: &str, text: &str| {
            let body = format!(
                r#"{{"hook_event_name":"PreToolUse","permission_mode":"{mode}","tool_name":"AskUserQuestion",
                "tool_input":{{"questions":[{{"question":"{text}","header":"{header}","options":[{{"label":"a"}}]}}]}}}}"#
            );
            let said = call_as(port, "POST", path, &body, &me());
            said.split("\r\n\r\n").nth(1).unwrap().to_string()
        };
        let back = r#"{"cause":"missing"}"#;
        // a session of Claude Code with no work of tf is left alone (no page is open: the terminal asks)
        call_as(port, "POST", "/hook", PROMPT, &me());
        assert_eq!(ask("/hook", "plan", "", "Which?"), "null");
        call_as(port, "POST", "/hook", LEFT, &me());
        call_as(port, "POST", "/session", "2", &me());
        call_as(port, "POST", "/hook", PROMPT, &me());
        for text in [
            "Which?",
            "Which? (from ^99)",
            "Which? ^p1",
            "Which? ^7 ^99",
            "Task 7: which?",
        ] {
            assert_eq!(ask("/hook", "plan", "", text), back, "{text}");
            // the host of a background agent waits for the owner, but not with this
            assert_eq!(ask("/host", "default", "", text), back, "{text}");
        }
        // the owner has seen none of them
        assert!(get(port, "/graph").contains("\"plans\":[]"));
        assert_eq!(ask("/hook", "plan", "", "Which? (from ^7)"), "null");
        call(port, "POST", "/plan/2/add", "title: new\n\n");
        assert_eq!(ask("/hook", "plan", "", "Which one? (from ^p1)"), "null");
        assert_eq!(ask("/hook", "plan", "End session", "Done?"), "null");
        let approved = r#"{"hook_event_name":"PostToolUse","tool_name":"ExitPlanMode"}"#;
        call_as(port, "POST", "/hook", approved, &me());
        assert_eq!(ask("/hook", "default", "", "Go on?"), "null");
    }

    #[test]
    fn a_session_taken_over_in_a_terminal_has_no_other_agent() {
        // the agent and a process it started, which outlives it when only the agent is ended
        let (home, port) = desk("resume", "echo $$ > pid; sleep 60 & echo $! > child; wait");
        let a = home.join("dev/a");
        assert!(call(port, "POST", "/play", "10").ends_with("started claude\n"));
        let json = until(port, "\"state\":\"planning\"");
        let of = json.split("\"claude\":\"").nth(1).unwrap();
        let claude = of.split('"').next().unwrap().to_string();
        let pid = |file: &str| {
            for _ in 0..1500 {
                let text = std::fs::read_to_string(a.join(file)).unwrap_or_default();
                if text.ends_with('\n') {
                    return text.trim().to_string();
                }
                thread::sleep(Duration::from_millis(20));
            }
            panic!("no {file}");
        };
        let pids = [pid("pid"), pid("child")];
        let runs = |pid: &String| {
            let out = Command::new("ps").args(["-o", "stat=", "-p", pid]).output();
            let stat = String::from_utf8(out.unwrap().stdout).unwrap();
            !stat.trim().is_empty() && !stat.starts_with('Z')
        };
        assert!(pids.iter().all(runs));
        let hand = || {
            let said = call(port, "POST", "/resume", &claude);
            assert!(said.starts_with("HTTP/1.1 200"), "{said}");
            Handed::decode(said.split_once("\r\n\r\n").unwrap().1)
        };
        // the answer comes when the process is gone, with the mode its work goes on in
        let handed = hand();
        assert!(!runs(&pids[0]) && !runs(&pids[1]));
        assert_eq!(handed.mode.as_deref(), Some("plan"));
        assert_eq!((&handed.root, handed.lost), (&a, false));
        let json = until(port, "\"state\":\"stopped\"");
        assert!(json.contains(IN_TERMINAL), "{json}");
        // the terminal speaks: it is the same session, and nothing is cut any more
        let n = handed.run.unwrap();
        let who = format!(
            "Tf-Root: {}\r\nTf-Claude: {claude}\r\nTf-Run: {n}\r\n",
            a.display()
        );
        call_as(port, "POST", "/hook", PROMPT, &who);
        until(port, "\"state\":\"resumed\"");
        assert_eq!(hand().mode, None);
        let none = call(port, "POST", "/resume", CLAUDE);
        assert!(none.starts_with("HTTP/1.1 404"), "{none}");
        std::fs::remove_dir_all(home).unwrap();
    }

    /// `desk`, with the files on the disk (a draft 3 in `dev/a`), read as the ui reads them.
    fn disk(name: &str, script: &str) -> (PathBuf, u16) {
        let (home, starter) = files(name, script);
        (home.clone(), disk_server(&home, starter))
    }

    /// The files of `disk`, and how a server over them starts `claude`.
    fn files(name: &str, script: &str) -> (PathBuf, Start) {
        let home = std::env::temp_dir().join(format!("tf-ui-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        for (p, text) in [
            ("dev/a", "## [todo] a one\n`10`\\\n`<20`\n\n## [todo] a seven\n`7`\n\n## [todo] a three\n`3`\n"),
            ("dev/b", "## [todo] b one\n`20`\n"),
        ] {
            std::fs::create_dir_all(home.join(p).join(".tf")).unwrap();
            std::fs::write(home.join(p).join(".tf/tf.md"), text).unwrap();
        }
        std::fs::create_dir_all(home.join(".tf")).unwrap();
        let home = home.canonicalize().unwrap();
        let roots = ["dev/a", "dev/b"].map(|p| format!("{}\n", home.join(p).display()));
        std::fs::write(home.join(".tf/projects"), roots.concat()).unwrap();
        let bin = fake_claude(&home, script);
        let starter = Start {
            path: Some(format!("{}:/usr/bin:/bin", bin.display())),
            hooks: false,
            ..Start::inherit(home.join(".tf").join(".agents"))
        };
        (home, starter)
    }

    /// What the threads of a server share, with no server.
    fn shared_of(state: State) -> Arc<Shared> {
        Arc::new(Shared {
            port: 0,
            state: Mutex::new(state),
            changed: Condvar::new(),
            pages: AtomicUsize::new(0),
            windows: AtomicUsize::new(0),
            view: Mutex::default(),
            opened: AtomicU64::new(0),
            stopping: AtomicBool::new(false),
        })
    }

    /// A server over the files of `home`, with its store.
    fn disk_server(home: &Path, starter: Starter) -> u16 {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let mut reader = Reader::new(home.to_path_buf());
        let store = Store::open(&crate::store::file(home)).unwrap();
        serve(
            listener,
            move || Ok(reader.read()),
            Duration::from_millis(20),
            Some(home.to_path_buf()),
            starter,
            Some(store),
        )
        .unwrap();
        port
    }

    #[test]
    fn a_change_of_the_phase_is_a_point_of_the_hooks_once() {
        use Phase::*;
        let go = |phases: &[Phase]| -> Vec<&str> {
            let mut p = Progress::default();
            let all = phases.iter().filter_map(|now| p.go(*now));
            all.map(Point::name).collect()
        };
        let whole = [
            Planning,
            Planning,
            Planned,
            Implementing,
            Asking,
            Implementing,
            Ended,
        ];
        assert_eq!(go(&whole), ["planning", "planned", "implemented"]);
        // a plan that is kept in planning is planned again; one that ends with it is no work
        let kept = [Planning, Planned, Planning, Planned, Ended];
        assert_eq!(go(&kept), ["planning", "planned", "planned"]);
        // it ends without the question; more work after the question ends once more
        assert_eq!(go(&[Implementing, Ended]), ["implemented"]);
        let more = [Asking, Implementing, Asking, Planning, Implementing, Ended];
        assert_eq!(
            go(&more),
            ["implemented", "implemented", "planning", "implemented"]
        );
        assert!(go(&[Unknown, Ended]).is_empty());
    }

    /// What `claude` prints for the call of a session hook.
    const SAID: &str = r#"{"result":"WORDS","usage":{"input_tokens":1000,"output_tokens":10},"modelUsage":{"claude-haiku-5-5":{}}}"#;

    #[test]
    fn the_hooks_of_a_session_run_at_its_points_and_keep_their_last_words() {
        // each call says its number, and the first one is slow
        let script = format!(
            "[ \"$2\" = --safe-mode ] || exit 0; n=$(ls ../in.* 2>/dev/null | wc -l | tr -d ' '); cat > ../in.$n; [ $n = 0 ] && while [ ! -f ../go ]; do sleep 0.02; done; [ $n = 2 ] && exit 3; echo '{}' | sed s/WORDS/said$n/",
            SAID
        );
        let (home, starter) = files("points", &script);
        std::fs::create_dir_all(home.join(".tf/hook")).unwrap();
        // the one of tf is off, and one of the owner runs
        std::fs::write(
            home.join(".tf/hook/title.md"),
            "---\nname: title\non:\n---\n",
        )
        .unwrap();
        let mine = "---\nname: mine\non: planning, planned, implemented\n---\nsay it\n";
        std::fs::write(home.join(".tf/hook/mine.md"), mine).unwrap();
        let off = "---\nname: models\non:\n---\n";
        std::fs::write(home.join(".tf/hook/models.md"), off).unwrap();
        let hooks = true;
        let port = disk_server(&home, Start { hooks, ..starter });
        let root = home.join("dev/a").display().to_string();
        let who = format!("Tf-Root: {root}\r\nTf-Claude: {CLAUDE}\r\n");
        let _page = page(port);
        call_as(port, "POST", "/session", "10", &who);
        call_as(port, "POST", "/hook", PROMPT, &who);
        let read = |n: usize| {
            for _ in 0..500 {
                let text = std::fs::read_to_string(home.join(format!("dev/in.{n}")));
                if let Some(text) = text.ok().filter(|t| !t.is_empty()) {
                    return text;
                }
                thread::sleep(Duration::from_millis(20));
            }
            panic!("no call {n}");
        };
        let first = read(0);
        assert!(first.starts_with("point: planning\n") && first.contains("## 10 a one"));
        // the plan is ready twice while the first call runs: the newest point only comes after it
        let exit = || {
            let who = who.clone();
            thread::spawn(move || plan_hook(port, "/hook", EXIT, &who))
        };
        let hook = exit();
        until(port, "\"approve\":true");
        call(port, "POST", "/plan/1/keep", "smaller");
        hook.join().unwrap();
        let hook = exit();
        until(port, "\"approve\":true");
        std::fs::write(home.join("dev/go"), "").unwrap();
        until(port, "\"text\":\"said1\",\"failed\":\"\"");
        let second = read(1);
        assert!(second.starts_with("point: planned\n") && second.contains("do it"));
        call(port, "POST", "/plan/1/start", "");
        hook.join().unwrap();
        // the end is told; a call that fails keeps the words of the one before
        call(port, "DELETE", "/session/1", "");
        let json = until(port, "\"text\":\"said1\",\"failed\":\"`claude` ended with");
        assert!(json.contains("\"history\":[{\"id\":1"), "{json}");
        assert!(read(2).starts_with("point: implemented\n"));
        assert!(!home.join("dev/in.3").exists());
        // the next server has the words, and what is there is no new point
        let port = disk_server(
            &home,
            Start {
                hooks,
                ..files_start(&home)
            },
        );
        until(port, "\"text\":\"said1\"");
        thread::sleep(Duration::from_millis(200));
        assert!(!home.join("dev/in.3").exists());
        std::fs::remove_dir_all(home).unwrap();
    }

    /// Starts the `claude` of `home` that is there already.
    fn files_start(home: &Path) -> Start {
        Start {
            path: Some(format!("{}/my bin:/usr/bin:/bin", home.display())),
            hooks: false,
            ..Start::inherit(home.join(".tf").join(".agents"))
        }
    }

    #[test]
    fn a_call_goes_with_its_session_and_its_use_is_counted() {
        let file = store::TempDb::new("calls");
        let mut st = State::new(vec![src(P, DOC)], None, no_start());
        st.keep_in(Store::open(&file.0).unwrap()).unwrap();
        st.starter.hooks = true;
        // planned with no task yet, then the task: the call and its words are of that session
        let id = st.plans_now(CLAUDE, Path::new(P));
        st.points();
        assert!(st.calls.is_empty());
        let add = plan::parse_add(&plan::add_body("new", &[], &[], "why")).unwrap();
        st.plan_event(id, add).unwrap();
        st.points();
        let n = st.calls[0].n;
        assert_eq!(
            (st.calls[0].session, st.calls[0].point),
            (id, Point::Planning)
        );
        assert!(st.call_of(n).unwrap().1.contains("## p1 new\n\nwhy"));
        st.begin(&[2], None, None, Some(CLAUDE)).unwrap();
        assert_eq!(st.calls[0].session, id);
        let said = Entry {
            pos: 4,
            at: 10,
            kind: Said::Owner,
            head: String::new(),
            text: "do".into(),
        };
        st.log(CLAUDE, &[said], &[], &[]);
        let answer = HookSaid {
            text: "words".into(),
            tokens: [10, 20, 30],
            model: "haiku-5-5".into(),
            cost: Some(5_000),
            secs: 3,
        };
        assert!(!st.called(n, Ok(answer.clone())));
        // the hook `title` has a fixed answer: another one is a failure, and changes no word
        let failed = "its answer is not the JSON of a title and a summary";
        assert_eq!(st.sessions[0].hooks[0].failed, failed);
        // it is counted beside the agent, and not in its planning
        let used = |s: &Session| (s.service[0].secs, s.service[0].fresh, s.service[0].cost);
        assert_eq!(used(&st.sessions[0]), (3, 10, 5_000));
        assert!(!st.stats.contains_key(&1) && st.calls.is_empty());
        let mut says = |text: &str| {
            st.reached(1, Point::Planned);
            let n = st.calls[0].n;
            let text = text.to_string();
            let said = HookSaid {
                text,
                ..HookSaid::default()
            };
            st.called(n, Ok(said));
            let s = &st.sessions[0];
            (s.title.clone(), s.hooks[0].text.clone())
        };
        let named = says(r#"{"title":"the new thing","summary":"it is new"}"#);
        assert_eq!(named.0, "the new thing");
        assert_eq!(named.1, "**the new thing**\n\nit is new");
        assert_eq!(says("no"), named);
        // the next call reads the words the session has, and so does the next server
        st.reached(1, Point::Planned);
        let input = st.call_of(st.calls[0].n).unwrap().1;
        assert!(input.contains("title now: the new thing\nsummary now: it is new"));
        st.persist();
        let (stored, _) = Store::open(&file.0).unwrap().sessions().unwrap();
        assert_eq!(stored[0].summary, "it is new");
        assert_eq!(stored[0].service, st.sessions[0].service);
        // they stay when the agent starts again
        st.begin(&[2], None, None, Some(CLAUDE)).unwrap();
        assert_eq!(
            (st.sessions[0].id, st.sessions[0].title.as_str()),
            (id, "the new thing")
        );
        let of = st.sessions[0].service.iter();
        assert_eq!(of.map(|u| u.cost).sum::<u64>(), 5_000);
        st.render();
        assert!(st
            .all
            .contains(r#","service":[["",0,0,0,0,0,2],["haiku-5-5",3,10,20,30,5,0]]"#));
        assert!(st
            .all
            .contains("\"title\":\"the new thing\",\"summary\":\"it is new\""));
        // the answer for a session that is gone is dropped
        let n = st.calls[0].n;
        st.sessions.clear();
        assert!(st.call_of(n).is_none() && !st.called(n, Ok(answer)));
        assert!(st.calls.iter().all(|c| c.n != n));
    }

    /// Plans the task 10 (and what `tf plan add` proposes) in `dev/a` and saves the plan as `tf hook`
    /// does.
    fn save_a_plan(home: &Path, port: u16) {
        save_the_plan(home, port, EXIT);
    }

    /// `EXIT` with a plan that may be queued.
    fn exit_to_queue() -> String {
        EXIT.replace("do it", r"do it\n\n## End\n\nQueue: yes")
    }

    fn save_the_plan(home: &Path, port: u16, exit: &str) {
        let root = home.join("dev/a");
        let who = format!("Tf-Root: {}\r\nTf-Claude: {CLAUDE}\r\n", root.display());
        call_as(port, "POST", "/session", "10 7", &who);
        let add = crate::plan::add_body("first", &[], &["7".into()], "why");
        assert!(call_as(port, "POST", "/plan/1/add", &add, &who).starts_with("HTTP/1.1 200"));
        let page = page(port);
        let hook = {
            let (who, exit) = (who.clone(), exit.to_string());
            thread::spawn(move || plan_hook(port, "/hook", &exit, &who))
        };
        until(port, "\"approve\":true");
        assert!(call(port, "POST", "/plan/1/save", "").starts_with("HTTP/1.1 200"));
        assert!(hook.join().unwrap().ends_with(r#"{"save":true}"#));
        crate::plan::save(port, &index::tf_md(&root), CLAUDE).unwrap();
        drop(page);
    }

    #[test]
    fn a_saved_plan_writes_its_tasks_and_waits_beside_the_history() {
        let (home, port) = disk("save", "exit 0");
        save_a_plan(&home, port);
        // the proposal is a task now, and the text says which
        let text = std::fs::read_to_string(home.join("dev/a/.tf/tf.md")).unwrap();
        let doc = Document::parse(&text);
        let new = doc.tasks.iter().find(|t| t.title == "first").unwrap();
        let id = new.id.unwrap();
        let json = until(port, "\"saved\":{\"changed\":[]}");
        assert!(json.contains("\"sessions\":[],\"history\":[]"), "{json}");
        assert!(
            json.contains(&format!(
                "do it\\n\\n## Tasks written from this plan\\n\\n* `p1` is the task {id}"
            )),
            "{json}"
        );
        for t in [10, 7, id] {
            let node = whole(&json, t);
            assert!(node.contains("\"state\":\"planned\""), "{node}");
            assert!(
                node.contains("\"regroom\":true,\"noplay\":\"\",\"locked\":false,\"groom\":true"),
                "{node}"
            );
        }
        // it outlives the server
        let port = disk_server(&home, no_start());
        until(port, "\"saved\":{\"changed\":[]}");
        // a change of a task outdates it, and a task that is gone too
        let file = home.join("dev/a/.tf/tf.md");
        std::fs::write(&file, text.replace("a seven", "a seven, and more")).unwrap();
        until(port, "\"saved\":{\"changed\":[7]}");
        std::fs::write(&file, text.replace("## [todo] a seven\n`7`\n", "")).unwrap();
        until(port, "\"saved\":{\"changed\":[7]}");
        // the same words again are the same task
        std::fs::write(&file, &text).unwrap();
        until(port, "\"saved\":{\"changed\":[]}");
        // discarded: its tasks are free, and the session is in the history
        assert!(call(port, "POST", "/plan/1/discard", "").starts_with("HTTP/1.1 200"));
        let json = get(port, "/graph?all=1");
        assert!(json.contains("\"history\":[{\"id\":1,"), "{json}");
        assert!(json.contains("\"planned\":[]") && !json.contains("\"next\""));
        assert!(node(&json, 7).contains("\"state\":\"todo\""));
        assert!(call(port, "POST", "/plan/1/discard", "").starts_with("HTTP/1.1 404"));
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn a_saved_plan_is_implemented_by_an_agent_unless_a_task_was_changed() {
        // it says how it was started, and ends as the file `go` says
        let script =
            "echo \"$2 $6\" > ../said; while [ ! -f go ]; do sleep 0.02; done; exit $(cat go)";
        let (home, port) = disk("implement", script);
        let go = home.join("dev/a/go");
        save_a_plan(&home, port);
        let file = home.join("dev/a/.tf/tf.md");
        let text = std::fs::read_to_string(&file).unwrap();
        // the file is read again at the start: the poll need not have seen the change
        std::fs::write(&file, text.replace("a seven", "a six")).unwrap();
        let no = call(port, "POST", "/plan/1/implement", "");
        assert!(
            no.starts_with("HTTP/1.1 409") && no.ends_with("saved: 7"),
            "{no}"
        );
        std::fs::write(&file, &text).unwrap();
        let start = || {
            let _ = std::fs::remove_file(&go);
            // the plan is with the session that had it last
            let json = get(port, "/graph?all=1");
            let id = json.split("\"planned\":[{\"id\":").nth(1).unwrap();
            let id = id.split(',').next().unwrap();
            let said = call(port, "POST", &format!("/plan/{id}/implement"), "");
            assert!(said.ends_with("started claude"), "{said}");
            until(port, "\"state\":\"implementing\"")
        };
        let json = start();
        assert!(
            json.contains("\"planned\":[]") && json.contains("\"sessions\":[{\"id\":2,"),
            "{json}"
        );
        assert!(whole(&json, 7).contains("\"state\":\"inprogress\""));
        assert!(call(port, "POST", "/plan/1/implement", "").starts_with("HTTP/1.1 409"));
        // the agent reads the plan and says its session: the plan stays with it
        let show = call(port, "GET", "/plan/2/saved", "");
        assert!(
            show.contains("\r\n\r\n10 ") && show.contains("\n\ndo it\n"),
            "{show}"
        );
        let n = json.split("/.tf/.agents/").last().unwrap();
        let n = n.split('.').next().unwrap();
        let root = home.join("dev/a").display().to_string();
        let who = format!("Tf-Root: {root}\r\nTf-Run: {n}\r\n");
        call_as(port, "POST", "/session", "10 7", &who);
        assert!(call(port, "GET", "/plan/2/saved", "").starts_with("HTTP/1.1 200"));
        // it fails: the plan waits again, with what went wrong
        std::fs::write(&go, "3").unwrap();
        let json = until(port, "\"state\":\"failed\"");
        assert!(
            json.contains("\"saved\":{\"changed\":[]}") && json.contains("\"sessions\":[]"),
            "{json}"
        );
        let said = std::fs::read_to_string(home.join("dev/said")).unwrap();
        assert_eq!(said, "/tf -p 2 auto\n");
        // the failed agent has a session of its own, which has the plan now
        assert!(json.contains("\"planned\":[{\"id\":2"), "{json}");
        assert!(json.contains("\"history\":[{\"id\":1,"), "{json}");
        // it ends well and touched nothing: the end from the page gives the plan back
        start();
        std::fs::write(&go, "0").unwrap();
        let json = until(port, "\"state\":\"done\"");
        let id = json.split("\"sessions\":[{\"id\":").nth(1).unwrap();
        let id = id.split(',').next().unwrap();
        let page = format!("Origin: http://127.0.0.1:{port}\r\n");
        assert!(
            call_as(port, "DELETE", &format!("/session/{id}"), "", &page)
                .starts_with("HTTP/1.1 200")
        );
        until(port, "\"saved\":{\"changed\":[]}");
        // the agent worked its tasks and ends its session: they are not of the plan any more
        let json = start();
        let own = json.split("\"sessions\":[{\"id\":").nth(1).unwrap();
        let own = format!("/session/{}", own.split(',').next().unwrap());
        let new = text.lines().skip_while(|l| !l.ends_with("] first")).nth(1);
        let new = new.unwrap().split('`').nth(1).unwrap();
        for id in ["10", "7", new] {
            call(
                port,
                "POST",
                &format!("{own}/update"),
                &format!("{id} working"),
            );
        }
        call(port, "DELETE", &own, "");
        let json = get(port, "/graph?all=1");
        assert!(
            json.contains("\"planned\":[]") && json.contains("{\"id\":1,\"root\":\"dev/a\""),
            "{json}"
        );
        std::fs::write(&go, "0").unwrap();
        std::fs::remove_dir_all(home).unwrap();
    }

    /// A server whose service model answers `SAID` with the words `answer` once the file `dev/go` is there,
    /// and writes what each call read to `dev/in.<n>`; the hook `title` is off, and an agent just waits.
    fn grooming(name: &str, answer: &str) -> (PathBuf, u16) {
        let said = SAID.replace("\"WORDS\"", &serde_json::json!(answer).to_string());
        let script = "[ \"$2\" = --safe-mode ] || exec sleep 5; n=$(ls ../in.* 2>/dev/null | wc -l | tr -d ' '); cat > ../in.$n; while [ ! -f ../go ]; do sleep 0.02; done; cat ../answer";
        let (home, starter) = files(name, script);
        std::fs::write(home.join("dev/answer"), said).unwrap();
        std::fs::create_dir_all(home.join(".tf/hook")).unwrap();
        let off = "---\nname: title\non:\n---\n";
        std::fs::write(home.join(".tf/hook/title.md"), off).unwrap();
        let hooks = true;
        let port = disk_server(&home, Start { hooks, ..starter });
        (home, port)
    }

    /// The words of an answer about the tasks 10 and 7 with links that exist and that do not.
    const LOOK: &str = r#"{"size":"small","model":"claude-sonnet-5-6","why":"one place","tasks":[{"id":10,"tags":["nope"],"after":[3,99]}]}"#;

    #[test]
    fn tasks_are_looked_at_once_before_a_play_that_takes_the_look_along() {
        let (home, port) = grooming("groom", LOOK);
        let calls = || {
            let all = std::fs::read_dir(home.join("dev")).unwrap().flatten();
            all.filter(|f| f.file_name().to_string_lossy().starts_with("in."))
                .count()
        };
        assert!(call(port, "POST", "/groom", "x").starts_with("HTTP/1.1 400"));
        assert!(call(port, "POST", "/groom", "99").starts_with("HTTP/1.1 200"));
        assert!(call(port, "POST", "/groom", "10 7").starts_with("HTTP/1.1 200"));
        until(port, "\"grooms\":[{\"ids\":[7,10],\"looks\":true}]");
        // the list opens again while it runs and after it: one look
        call(port, "POST", "/groom", "7 10");
        std::fs::write(home.join("dev/go"), "").unwrap();
        let json = until(port, "\"advice\":{\"model\":\"claude-sonnet-5-6\"");
        assert!(json.contains("\"guess\":[\"after 3 a three\"]"), "{json}");
        // no session, so nothing in any statistics
        assert!(json.contains("\"sessions\":[]"), "{json}");
        call(port, "POST", "/groom", "10 7");
        assert_eq!(calls(), 1);
        let read = std::fs::read_to_string(home.join("dev/in.0")).unwrap();
        assert!(read.starts_with("point: groom\n"), "{read}");
        assert!(read.contains("claude-opus-5-6") && read.contains("## 10 [todo] a one"));
        assert!(read.contains("## 7 [todo] a seven"));
        assert!(
            read.contains("# What blocks them\n* 20 [todo] b one\n"),
            "{read}"
        );
        // the play takes it along: the session has the words, the use and the guess
        call(port, "POST", "/play?to=new", "10 7");
        let json = until(port, "for the planning: Sonnet 5.6 · small · one place");
        assert!(json.contains("\"grooms\":[]") && json.contains("\"service\":[["));
        assert!(!json.contains("\"advice\""), "{json}");
        let guess = call(port, "GET", "/plan/1/guess", "");
        assert!(guess.ends_with("\r\n\r\n10\tafter 3 a three\n"), "{guess}");
        assert!(call(port, "GET", "/plan/3/guess", "").ends_with("\r\n\r\n"));
        std::fs::remove_dir_all(home).unwrap();
    }

    /// What the hook says of a task: a tag and links that exist and that do not.
    const GROOMED: &str = "{\"tags\":[\"ui\",\"nope\"],\"after\":[3,99,30],\"before\":[],\"cause\":[],\"title\":\"a clear title\",\"description\":\"# Why\\nit helps\",\"type\":\"bug\",\"verdict\":\"todo\",\"why\":\"3 is done\",\"open\":[{\"question\":\"which one?\",\"options\":[\"a\",\"b\"]}]}";

    /// A server with the draft 30 and the task 40 of the backlog in `dev/a`. The hook that grooms writes the
    /// links, waits for the file `dev/go` and says `GROOMED`; its calls read `dev/in.<n>`. The `tf` that writes
    /// puts its arguments in `dev/args`, its input in `dev/desc`, takes `dev/after.md` as the new `tf.md`, and
    /// fails while `dev/broken` is there.
    fn groomer(name: &str) -> (PathBuf, u16) {
        use std::os::unix::fs::PermissionsExt;
        let script = "[ \"$2\" = --safe-mode ] || exec sleep 5; in=$(cat); case \"$in\" in 'point: grooming'*) n=$(ls ../in.* 2>/dev/null | wc -l | tr -d ' '); echo \"$*\" > ../model.$n; echo \"$in\" > ../in.$n; cat ../part; while [ ! -f ../go ]; do sleep 0.02; done; cat ../answer;; *) cat ../look;; esac";
        let (home, starter) = files(name, script);
        let more = "\n## [draft] raw words\n`30`\n\n## [backlog] an old one\n`40` `ui`\nold text\n\n## [done] with a tag\n`50` `ui`\n";
        let md = home.join("dev/a/.tf/tf.md");
        let text = std::fs::read_to_string(&md).unwrap() + more;
        std::fs::write(&md, text).unwrap();
        let said = |words: &str| {
            let words = serde_json::json!(words).to_string();
            SAID.replace("\"WORDS\"", &words) + "\n"
        };
        std::fs::write(home.join("dev/answer"), said(GROOMED)).unwrap();
        std::fs::write(home.join("dev/look"), said(LOOK)).unwrap();
        let start = &GROOMED[..GROOMED.find("\"title\"").unwrap() + 12];
        let part = serde_json::json!({"type": "stream_event", "event": {"type": "content_block_delta",
            "delta": {"type": "text_delta", "text": start}}});
        std::fs::write(home.join("dev/part"), format!("{part}\n")).unwrap();
        std::fs::create_dir_all(home.join(".tf/hook")).unwrap();
        let off = "---\nname: title\non:\n---\n";
        std::fs::write(home.join(".tf/hook/title.md"), off).unwrap();
        let tf = home.join("tf");
        let writes = "#!/bin/sh\nfor a in \"$@\"; do echo \"$a\"; done > ../args; cat > ../desc\n[ -f ../broken ] && { echo 'tf: no room' >&2; exit 1; }\ncp ../after.md .tf/tf.md\n";
        std::fs::write(&tf, writes).unwrap();
        std::fs::set_permissions(&tf, std::fs::Permissions::from_mode(0o755)).unwrap();
        let hooks = true;
        let port = disk_server(
            &home,
            Start {
                hooks,
                tf,
                ..starter
            },
        );
        (home, port)
    }

    #[test]
    fn a_folder_is_seeded_from_the_page_and_drawn() {
        let (home, port) = groomer("seed");
        let get = |path: &str| call(port, "GET", path, "");
        let post = |body: serde_json::Value| call(port, "POST", "/seed", &body.to_string());
        std::fs::create_dir_all(home.join("dev/new/.git")).unwrap();
        assert!(get("/seed/repos").ends_with("[[\"dev/new\",\"git\"]]"));
        std::fs::remove_dir(home.join("dev/new/.git")).unwrap();
        assert!(get("/seed/folders?path=dev%2Fn").ends_with("[[\"dev/new\",\"\"]]"));
        let said = get("/seed?path=dev%2Fnew");
        for part in [
            "\"exists\":true",
            "\"git\":false",
            "\"tf\":false",
            "\"push\":\"offer\"",
            "# new\\n",
        ] {
            assert!(said.contains(part), "{part}: {said}");
        }
        for bad in ["..%2Fx", "", "%2Fetc", "dev%2Fno%2Fx"] {
            let said = get(&format!("/seed?path={bad}"));
            assert!(said.starts_with("HTTP/1.1 409"), "{said}");
        }
        for body in [
            serde_json::json!({"path": "../x", "set": {}}),
            serde_json::json!({"path": "dev/new"}),
            serde_json::json!({"path": "dev/new", "set": {"push": 1}}),
            serde_json::json!({"path": "dev/new", "set": {"push": "maybe"}}),
        ] {
            assert!(post(body).starts_with("HTTP/1.1 409"));
        }
        assert!(!home.join("dev/new/.tf").exists());
        // no page of another site seeds
        let body = serde_json::json!({"path": "dev/new", "grow": true, "set": {"push": "never"}});
        let other = "Origin: http://evil.example\r\n";
        let said = call_as(port, "POST", "/seed", &body.to_string(), other);
        assert!(said.starts_with("HTTP/1.1 403"), "{said}");
        let said = post(body);
        assert!(said.starts_with("HTTP/1.1 200"), "{said}");
        assert!(said.contains("\"root\":\"dev/new\""));
        until(port, "grow the seed");
        assert!(home.join("dev/new/.claude/skills/tf-new-settings").is_dir());
        assert!(get("/seed?path=dev/new").contains("\"registered\":true"));
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn the_settings_of_a_registered_project_are_read_and_written() {
        let (home, port) = groomer("config");
        let get = |root: &str| call(port, "GET", &format!("/config?root={root}"), "");
        let post = |body: serde_json::Value| call(port, "POST", "/config", &body.to_string());
        let first = get("dev%2Fa");
        assert!(first.starts_with("HTTP/1.1 200"), "{first}");
        assert!(first.contains("\"written\":false") && first.contains("\"push\":\"offer\""));
        let set = serde_json::json!({"push": "never", "deploy-commands": "make\nmake deploy"});
        let said = post(serde_json::json!({"root": "dev/a", "set": set}));
        assert!(said.contains("\"written\":true") && said.contains("\"push\":\"never\""));
        assert!(get("dev/a").contains("make\\nmake deploy"));
        let file = home.join("dev/a/.claude/skills/tf-a-settings/SKILL.md");
        let text = std::fs::read_to_string(&file).unwrap();
        // no other folder, no other key, and nothing over a broken file
        for body in [
            serde_json::json!({"root": "dev/nope", "set": {"push": "offer"}}),
            serde_json::json!({"root": "../x", "set": {"push": "offer"}}),
            serde_json::json!({"root": "~", "set": {"push": "offer"}}),
            serde_json::json!({"root": "dev/a", "set": {"pull": "offer"}}),
            serde_json::json!({"root": "dev/a", "set": {"push": 1}}),
            serde_json::json!({"root": "dev/a", "set": {}}),
            serde_json::json!({"root": "dev/a"}),
        ] {
            assert!(post(body).starts_with("HTTP/1.1 409"));
        }
        assert!(get("dev/nope").starts_with("HTTP/1.1 409"));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
        let broken = text.replace("* push: `never`", "* push: `maybe`");
        std::fs::write(&file, &broken).unwrap();
        assert!(get("dev/a").contains("`push` is `offer` or `never`"));
        let said = post(serde_json::json!({"root": "dev/a", "set": {"merge": "never"}}));
        assert!(said.starts_with("HTTP/1.1 409"));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), broken);
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn a_task_that_is_typed_gets_a_title_tags_and_links_that_exist() {
        let (home, port) = groomer("propose");
        let ask = |body: serde_json::Value| call(port, "POST", "/propose", &body.to_string());
        let typed = serde_json::json!({"root": "dev/a", "type": "bug", "title": "", "desc": "the page of three is slow"});
        let answer = |words: &str| {
            let words = serde_json::json!(words).to_string();
            std::fs::write(home.join("dev/look"), SAID.replace("\"WORDS\"", &words)).unwrap();
        };
        // the fake answers any point but `grooming` with the file `look`
        answer(
            r#"{"title":"three is slow","tags":["ui","nope"],"links":[{"id":3,"as":"after","sure":40},{"id":99,"as":"after","sure":99},{"id":3,"as":"before","sure":9},{"id":10,"as":"before","sure":70},{"id":7,"as":"cause","sure":170}]}"#,
        );
        let said = ask(typed.clone());
        let json: serde_json::Value =
            serde_json::from_str(&said[said.find('{').unwrap()..]).unwrap();
        let want = serde_json::json!({"title": "three is slow", "tags": ["ui"], "links": [
            {"id": 7, "as": "cause", "sure": 100}, {"id": 10, "as": "before", "sure": 70}, {"id": 3, "as": "after", "sure": 40}]});
        assert_eq!(json, want);
        // a tag it has is none to propose
        let mut tagged = typed.clone();
        tagged["tags"] = serde_json::json!(["ui"]);
        assert!(ask(tagged).contains("\"tags\":[]"));
        // nothing is a session, or written
        assert!(get(port, "/graph?all=1").contains("\"sessions\":[]"));
        let mut other = typed.clone();
        other["root"] = "dev/x".into();
        assert!(ask(other).ends_with("no registered project `dev/x`"));
        answer("no json");
        assert!(ask(typed.clone()).ends_with("has no title"));
        let off = "---\nname: propose\non:\n---\n";
        std::fs::write(home.join(".tf/hook/propose.md"), off).unwrap();
        let said = ask(typed);
        assert!(said.starts_with("HTTP/1.1 409") && said.ends_with("is switched off"));
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn an_unfinished_task_is_kept_with_its_images_until_it_is_created() {
        use std::os::unix::fs::PermissionsExt;
        let (home, port) = groomer("drafts");
        let body = |said: String| said.split_once("\r\n\r\n").unwrap().1.to_string();
        let gif = "GIF89a-1";
        let keep = |key: u64, title: &str| {
            let head = serde_json::json!({"draft": key, "root": "dev/a", "title": title, "desc": "why",
                "type": "bug", "images": [{"name": "a.gif", "size": gif.len()}]});
            call(port, "POST", "/drafts", &format!("{head}\n{gif}"))
        };
        assert_eq!(body(get(port, "/drafts")), "[]");
        // a title is not needed yet
        assert!(keep(7, "").starts_with("HTTP/1.1 200"));
        let list: serde_json::Value = serde_json::from_str(&body(keep(8, "x"))).unwrap();
        let keys = |v: &serde_json::Value| -> Vec<u64> {
            let all = v.as_array().unwrap().iter();
            all.map(|d| d["draft"].as_u64().unwrap()).collect()
        };
        assert_eq!(keys(&list), [8, 7]);
        assert_eq!(list[1]["images"][0]["name"], "a.gif");
        assert_eq!(body(get(port, "/drafts/7/images")), gif);
        assert!(get(port, "/drafts/9/images").starts_with("HTTP/1.1 404"));
        assert!(get(port, "/drafts/x").starts_with("HTTP/1.1 404"));
        for bad in [
            "no json",
            r#"{"root":"dev/a","title":"no key"}"#,
            "{\"draft\":1,\"root\":\"a\",\"title\":\"\",\"images\":[{\"name\":\"t\",\"size\":4}]}\ntext",
        ] {
            assert!(call(port, "POST", "/drafts", bad).starts_with("HTTP/1.1 400"));
        }
        assert!(call(port, "DELETE", "/drafts", "").starts_with("HTTP/1.1 405"));
        // it goes when `tf new` wrote the task, and not before
        let writes = "#!/bin/sh\ncat > /dev/null\n[ -f ../broken ] && { echo 'no room' >&2; exit 1; }\nprintf '\\n## [draft] typed\\n`60`\\n' >> .tf/tf.md\necho 'created 60'\n";
        std::fs::write(home.join("tf"), writes).unwrap();
        let exec = std::fs::Permissions::from_mode(0o755);
        std::fs::set_permissions(home.join("tf"), exec).unwrap();
        let task = serde_json::json!({"draft": 7, "root": "dev/a", "title": "x"}).to_string();
        let left = || keys(&serde_json::from_str(&body(get(port, "/drafts"))).unwrap());
        std::fs::write(home.join("dev/broken"), "").unwrap();
        assert!(call(port, "POST", "/new", &task).starts_with("HTTP/1.1 409"));
        assert_eq!(left(), [8, 7]);
        std::fs::remove_file(home.join("dev/broken")).unwrap();
        assert!(call(port, "POST", "/new", &task).starts_with("HTTP/1.1 200"));
        assert_eq!(left(), [8]);
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn a_typed_task_is_written_by_tf_new_in_its_project() {
        use std::os::unix::fs::PermissionsExt;
        let (home, port) = groomer("typed");
        let json = get(port, "/graph?all=1");
        assert!(json.contains(r#""roots":["dev/a","dev/b"]"#), "{json}");
        // what is wrong is refused before anything runs
        let new = |body: serde_json::Value| call(port, "POST", "/new", &body.to_string());
        for (bad, why) in [
            (
                serde_json::json!({"root": "dev/c", "title": "x"}),
                "`dev/c`",
            ),
            (
                serde_json::json!({"root": "dev/a", "title": " "}),
                "one non-empty line",
            ),
            (
                serde_json::json!({"root": "dev/a", "title": "a\nb"}),
                "one non-empty line",
            ),
            (
                serde_json::json!({"root": "dev/a", "title": "-b"}),
                "option",
            ),
            (
                serde_json::json!({"root": "dev/a", "title": "x", "tags": ["12"]}),
                "valid tag",
            ),
            (
                serde_json::json!({"root": "dev/a", "title": "x", "tags": ["-b"]}),
                "valid tag",
            ),
            (serde_json::json!({"title": "x"}), "no task"),
            (
                serde_json::json!({"root": "dev/a", "title": "x", "after": ["-b"]}),
                "no task",
            ),
            (
                serde_json::json!({"root": "dev/a", "title": "x", "type": "epic"}),
                "no task",
            ),
            (
                serde_json::json!({"root": "dev/a", "title": "x", "priority": "soon"}),
                "no task",
            ),
            (
                serde_json::json!({"root": "dev/a", "title": "x", "type": "job", "groom": true}),
                "not groomed",
            ),
            (
                serde_json::json!({"root": "dev/a", "title": "x", "groom": true, "model": "opus-9"}),
                "no such model",
            ),
        ] {
            let said = new(bad);
            assert!(
                said.starts_with("HTTP/1.1 409") && said.contains(why),
                "{said}"
            );
        }
        assert!(call(port, "GET", "/new", "").starts_with("HTTP/1.1 409"));
        assert!(!home.join("dev/args").exists());
        // the `tf` of the test takes the draft 60 into the file
        let writes = "#!/bin/sh\npwd > ../cwd; for a in \"$@\"; do echo \"$a\"; done > ../args; cat > ../desc\n[ -f ../broken ] && { echo 'tf new: no room' >&2; exit 1; }\nprintf '\\n## [draft] typed\\n`60`\\n' >> .tf/tf.md\necho 'created 60'\n";
        std::fs::write(home.join("tf"), writes).unwrap();
        let exec = std::fs::Permissions::from_mode(0o755);
        std::fs::set_permissions(home.join("tf"), exec).unwrap();
        let task = |groom: bool| {
            serde_json::json!({"root": "dev/b", "title": " a new one ", "tags": ["ui", "x"],
                "after": [3, 10], "before": [], "cause": [50], "priority": "high",
                "desc": "why\n## not a task\n", "groom": groom, "model": "claude-sonnet-5-6"})
        };
        std::fs::write(home.join("dev/broken"), "").unwrap();
        let said = new(task(false));
        assert!(said.starts_with("HTTP/1.1 409") && said.ends_with("tf new: no room"));
        std::fs::remove_file(home.join("dev/broken")).unwrap();
        let said = new(task(true));
        assert!(said.ends_with("\r\n\r\ntask 60\nsession 60\n"), "{said}");
        let read = |f: &str| std::fs::read_to_string(home.join("dev").join(f)).unwrap();
        assert!(read("cwd").trim().ends_with("dev/b"));
        assert_eq!(
            read("args"),
            "new\na new one\n--priority\nhigh\n-t\nui\nx\n--after\n3\n10\n--cause\n50\n-d\n-\n"
        );
        assert_eq!(read("desc"), "why\n\n**not a task**");
        for (kind, option) in [
            ("task", ""),
            ("bug", "--bug\n"),
            ("question", "-q\n"),
            ("job", "--job\n"),
        ] {
            let said = new(serde_json::json!({"root": "dev/b", "title": "x", "type": kind}));
            assert!(said.starts_with("HTTP/1.1 200"), "{said}");
            assert_eq!(read("args"), format!("new\nx\n{option}"));
        }
        let json = until(port, "\"title\":\"typed\"");
        assert!(json.contains("\"sessions\":[{\"id\":1"), "{json}");
        assert!(
            json.contains("\"model\":\"claude-sonnet-5-6\",\"verdict\""),
            "{json}"
        );
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn the_images_of_a_typed_task_are_stored_linked_and_served() {
        use std::os::unix::fs::PermissionsExt;
        let png = crate::images::tests::PNG;
        let (home, port) = groomer("images");
        let writes = "#!/bin/sh\ncat > ../desc\n[ -f ../broken ] && { echo 'tf new: no room' >&2; exit 1; }\nprintf '\\n## [draft] typed\\n`60`\\n' >> .tf/tf.md\necho 'created 60'\n";
        std::fs::write(home.join("tf"), writes).unwrap();
        let exec = std::fs::Permissions::from_mode(0o755);
        std::fs::set_permissions(home.join("tf"), exec).unwrap();
        let send = |desc: &str, size: usize, bytes: &[u8]| {
            let head = serde_json::json!({"root": "dev/b", "title": "x", "desc": desc,
                "images": [{"name": "a shot.png", "size": size}]});
            let body = [head.to_string().as_bytes(), b"\n", bytes].concat();
            let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
            let head = format!(
                "POST /new HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Length: {}\r\n\r\n",
                body.len()
            );
            s.write_all(&[head.as_bytes(), &body].concat()).unwrap();
            let mut out = String::new();
            s.read_to_string(&mut out).unwrap();
            out
        };
        let stored = || {
            let all = std::fs::read_dir(home.join("dev/b/.tf/images"));
            let all = all.into_iter().flatten().flatten();
            let names = all.map(|f| f.file_name().into_string().unwrap());
            names.collect::<Vec<String>>()
        };
        // nothing is left of a task that is not written
        assert!(send("", 4, b"text").contains("no PNG, JPEG, GIF or WebP"));
        assert!(send("", 99, png).contains("not complete"));
        std::fs::write(home.join("dev/broken"), "").unwrap();
        assert!(send("", png.len(), png).ends_with("no room"));
        assert_eq!(stored(), Vec::<String>::new());
        std::fs::remove_file(home.join("dev/broken")).unwrap();
        // the text first, then the image; an image alone is a description too
        let said = send("why", png.len(), png);
        assert!(said.starts_with("HTTP/1.1 200"), "{said}");
        let file = stored().pop().unwrap();
        let line = format!("![a shot.png](images/{file})");
        let desc = || std::fs::read_to_string(home.join("dev/desc")).unwrap();
        assert_eq!(desc(), format!("why\n\n{line}"));
        let got = get(port, &format!("/image/60/{file}"));
        assert!(got.starts_with("HTTP/1.1 200") && got.contains("Content-Type: image/png"));
        assert!(got.contains("nosniff") && got.ends_with("rest"));
        for bad in [
            format!("/image/99/{file}"),
            format!("/image/10/{file}"),
            "/image/60/1-1.png".to_string(),
            "/image/60/../tf.md".to_string(),
        ] {
            assert!(get(port, &bad).starts_with("HTTP/1.1 404"), "{bad}");
        }
        send("", png.len(), png);
        assert!(desc().starts_with("![a shot.png](images/"));
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn a_grooming_runs_with_the_picked_model_else_with_the_one_of_the_hook() {
        let (home, port) = groomer("groom-model");
        std::fs::write(home.join("dev/go"), "").unwrap();
        // the arguments of the call `n` once the grooming is ready
        let ran = |n: usize| {
            until(port, "\"state\":\"ready\"");
            std::fs::read_to_string(home.join(format!("dev/model.{n}"))).unwrap()
        };
        let post = |path: &str, body: &str| call(port, "POST", path, body);
        assert!(post("/grooming?model=opus-9", "40").starts_with("HTTP/1.1 409"));
        assert!(get(port, "/graph?all=1").contains("\"sessions\":[]"));
        post("/grooming", "40");
        assert!(ran(0).contains("--model haiku "));
        // again with another one, which the page shows
        assert!(post("/grooming/1/40/again?model=x", "").starts_with("HTTP/1.1 409"));
        post("/grooming/1/40/again?model=claude-opus-5-6", "");
        assert!(ran(1).contains("--model claude-opus-5-6 "));
        assert!(get(port, "/graph?all=1").contains("\"model\":\"claude-opus-5-6\",\"verdict\""));
        // it is not remembered
        post("/grooming/1/40/discard", "");
        post("/grooming?model=claude-sonnet-5-6", "40");
        assert!(ran(2).contains("--model claude-sonnet-5-6 "));
        post("/grooming/2/40/again", "");
        assert!(ran(3).contains("--model haiku "));
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn a_draft_is_groomed_in_memory_corrected_and_written_when_it_is_accepted() {
        let (home, port) = groomer("groom-draft");
        let md = home.join("dev/a/.tf/tf.md");
        let was = std::fs::read_to_string(&md).unwrap();
        let json = get(port, "/graph?all=1");
        // two of them are drafts or in the backlog, the other ones are open
        assert_eq!(json.matches("\"groom\":true").count(), 6, "{json}");
        // an open task without words, and one nobody knows
        for bad in ["10", "99", ""] {
            assert!(call(port, "POST", "/grooming", bad).starts_with("HTTP/1.1 409"));
        }
        let said = call(port, "POST", "/grooming", "30 10");
        assert!(said.ends_with("\r\n\r\nsession 1\n"), "{said}");
        // the links are there while it is written, what does not exist never is, and no title yet
        let json = until(port, "\"tags\":[\"ui\"]");
        assert!(json.contains("\"state\":\"runs\""), "{json}");
        assert!(!json.contains("nope") && !json.contains("a clear title"));
        // it is a session: nobody grooms or plays it now, or accepts what is not there
        assert_eq!(json.matches("\"groom\":true").count(), 5);
        for (path, body) in [
            ("/grooming", "30"),
            ("/grooming/1/30/accept", "todo"),
            ("/grooming/1/30/again", "x"),
        ] {
            assert!(call(port, "POST", path, body).starts_with("HTTP/1.1 409"));
        }
        std::fs::write(home.join("dev/go"), "").unwrap();
        let json = until(port, "\"state\":\"ready\"");
        assert!(json.contains("a clear title") && json.contains("**Why**"));
        assert!(json.contains("\"why\":\"3 is done\"") && json.contains("which one?"));
        assert!(json.contains("\"options\":[{\"label\":\"a\""), "{json}");
        // a draft has no verdict
        assert!(json.contains("\"verdict\":\"\""), "{json}");
        // its question is one of the plan, for the page
        assert!(
            json.contains("\"text\":\"30: which one?\"") && json.contains("\"awaits\":\"page\"")
        );
        assert!(call(port, "POST", "/plan/1/answer", "q1 a").starts_with("HTTP/1.1 200"));
        until(port, "\"answer\":\"a\",\"change\":true");
        call(port, "POST", "/plan/1/answer", "q1 my own");
        until(port, "\"answer\":\"my own\"");
        until(port, "\"advice\":{\"model\":\"claude-sonnet-5-6\"");
        assert_eq!(std::fs::read_to_string(&md).unwrap(), was);
        let store = std::fs::read(crate::store::file(&home)).unwrap();
        assert!(!String::from_utf8_lossy(&store).contains("a clear title"));
        // the owner corrects it
        let edit = |body: &str| call(port, "POST", "/grooming/1/30/edit", body);
        let head = "task: 30\ntype: task\n";
        for bad in [
            "title: \n\nx",
            "title: x\nafter: 99\n\nx",
            "title: x\nafter: 30\n\nx",
            "title: x\ntag: a b\n\nx",
        ] {
            let said = edit(&format!("{head}{bad}"));
            assert!(said.starts_with("HTTP/1.1 409"), "{bad}: {said}");
        }
        // the type the model says fits is proposed, and is not the one of the task
        assert!(json.contains("\"fits\":\"bug\""), "{json}");
        assert!(!json.contains("\"type\":\"bug\""), "{json}");
        let good = edit("task: 30\ntype: question\ntitle: my title\ntag: ui\n\n## mine");
        assert!(good.starts_with("HTTP/1.1 200"), "{good}");
        until(port, "my title");
        // a draft becomes a todo only; what `tf` says is on the card and the result stays
        assert!(call(port, "POST", "/grooming/1/30/accept", "rip").starts_with("HTTP/1.1 409"));
        std::fs::write(home.join("dev/broken"), "").unwrap();
        let said = call(port, "POST", "/grooming/1/30/accept", "todo");
        assert!(said.ends_with("no room"), "{said}");
        let json = until(port, "no room");
        assert!(json.contains("my title") && json.contains("\"state\":\"ready\""));
        std::fs::remove_file(home.join("dev/broken")).unwrap();
        let after = was.replace("[draft] raw words", "[todo] my title");
        std::fs::write(home.join("dev/after.md"), after).unwrap();
        let said = call(port, "POST", "/grooming/1/30/accept", "todo");
        assert!(said.starts_with("HTTP/1.1 200"), "{said}");
        let args = std::fs::read_to_string(home.join("dev/args")).unwrap();
        let want = "prepare\n30\n--to\ntodo\n--title\nmy title\n-t\nui\n-q\n-d\n-\n";
        assert_eq!(args, want);
        let desc = std::fs::read_to_string(home.join("dev/desc")).unwrap();
        assert_eq!(desc, "**mine**\n\n* which one? my own");
        // it is in the history with what it used, and the list of `plan` has the model at once
        let json = until(port, "\"history\":[{\"id\":1");
        // groomed is not done
        assert!(!json.contains("\"status\":\"done\""), "{json}");
        assert!(json.contains("\"sessions\":[]") && json.contains("\"service\":[["));
        call(port, "POST", "/groom", "30");
        let json = get(port, "/graph?all=1");
        assert!(json.contains("\"grooms\":[{\"ids\":[30]"), "{json}");
        assert!(json.contains("\"advice\":{\"model\":\"claude-sonnet-5-6\""));
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn tasks_that_are_groomed_together_have_one_session_until_the_next_one_plans_them() {
        let (home, port) = groomer("groom-group");
        std::fs::write(home.join("dev/go"), "").unwrap();
        let post = |path: &str, body: &str| call(port, "POST", path, body);
        let said = post("/grooming", "30 40");
        assert!(said.ends_with("\r\n\r\nsession 1\n"), "{said}");
        let json = until_times(port, "\"state\":\"ready\"", 2);
        assert!(json.contains("\"next\":\"groom\""), "{json}");
        let tasks = |ids: &[u64]| {
            let one = |id: &u64| format!("{{\"id\":{id},\"status\":\"pending\"}}");
            let all: Vec<String> = ids.iter().map(one).collect();
            format!("\"tasks\":[{}]", all.join(","))
        };
        assert!(json.contains(&tasks(&[30, 40])), "{json}");
        // its results wait: no play takes a task of it, and no agent
        let said = post("/play", "30");
        assert!(said.contains("the session 1 grooms"), "{said}");
        assert!(post("/session", "40").starts_with("HTTP/1.1 409"));
        // its first task is discarded: it goes on with the other one, and keeps its id
        assert!(post("/grooming/1/30/discard", "").starts_with("HTTP/1.1 200"));
        let json = get(port, "/graph?all=1");
        assert!(json.contains("\"sessions\":[{\"id\":1,"), "{json}");
        assert!(json.contains(&tasks(&[40])), "{json}");
        // one that is free gets a session of its own
        let said = post("/grooming", "30");
        assert!(said.contains("session 2"), "{said}");
        until_times(port, "\"state\":\"ready\"", 2);
        // accepted: it ends, and rests with its task, in the next server too
        let md = std::fs::read_to_string(home.join("dev/a/.tf/tf.md")).unwrap();
        let after = md.replace("[backlog] an old one", "[todo] a new one");
        std::fs::write(home.join("dev/after.md"), after).unwrap();
        assert!(post("/grooming/1/40/accept", "todo").starts_with("HTTP/1.1 200"));
        let json = until(port, "\"next\":\"plan\"");
        assert!(json.contains("\"history\":[{\"id\":1,"), "{json}");
        let port = disk_server(&home, files_start(&home));
        let json = until(port, "\"next\":\"plan\"");
        assert!(
            json.contains("\"sessions\":[],\"history\":[{\"id\":1,"),
            "{json}"
        );
        // it was groomed, which the next server knows, and the plan waits for the owner
        assert!(
            whole_session(&json, 1).contains("\"stages\":[[\"done\","),
            "{json}"
        );
        assert!(
            whole(&json, 40).contains("[[\"done\",[[1,")
                && whole(&json, 40).contains("[\"waits\",[]],[\"todo\",[]],[\"todo\",[]]]"),
            "{json}"
        );
        assert!(whole_session(&json, 1).contains("\"block\":\"groomed\""));
        // a play is the next session, and this one is history: its next step is gone
        let said = call(port, "POST", "/play", "40");
        assert!(said.contains("session 2\n"), "{said}");
        let json = get(port, "/graph?all=1");
        assert!(json.contains("\"sessions\":[{\"id\":2,"), "{json}");
        let old = whole_session(&json, 1);
        assert!(
            old.contains("\"block\":\"history\"") && !old.contains("\"next\""),
            "{old}"
        );
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn a_task_of_the_backlog_is_groomed_again_discarded_and_refused_when_it_changed() {
        let (home, port) = groomer("groom-backlog");
        std::fs::write(home.join("dev/go"), "").unwrap();
        let md = home.join("dev/a/.tf/tf.md");
        let was = std::fs::read_to_string(&md).unwrap();
        call(port, "POST", "/grooming", "40");
        let json = until(port, "\"state\":\"ready\"");
        assert!(json.contains("\"backlog\":true") && json.contains("\"verdict\":\"todo\""));
        // again: the hook reads its last answer and the words
        call(port, "POST", "/plan/1/answer", "q1 b");
        call(port, "POST", "/grooming/1/40/again", "shorter please");
        let read = |n: usize| {
            for _ in 0..1500 {
                let text = std::fs::read_to_string(home.join(format!("dev/in.{n}")));
                if let Some(text) = text.ok().filter(|t| !t.is_empty()) {
                    return text;
                }
                thread::sleep(Duration::from_millis(20));
            }
            panic!("no call {n}");
        };
        let first = read(0);
        assert!(first.contains("old text") && !first.contains("shorter"));
        let text = read(1);
        assert!(text.contains("shorter please") && text.contains("a clear title"));
        assert!(text.contains("You asked: which one?\nThe answer: b\n\nshorter please"));
        until(port, "\"state\":\"ready\"");
        // discarded: nothing is left of it, and the file is as it was
        assert!(call(port, "POST", "/grooming/1/40/discard", "").starts_with("HTTP/1.1 200"));
        let json = get(port, "/graph?all=1");
        assert!(json.contains("\"sessions\":[]") && json.contains("\"history\":[]"));
        assert!(!json.contains("a clear title"), "{json}");
        assert_eq!(std::fs::read_to_string(&md).unwrap(), was);
        // the task is changed under it
        call(port, "POST", "/grooming", "40");
        until(port, "\"state\":\"ready\"");
        std::fs::write(&md, was.replace("old text", "new text")).unwrap();
        let said = call(port, "POST", "/grooming/2/40/accept", "backlog");
        assert!(said.contains("the task was changed since"), "{said}");
        assert!(!home.join("dev/args").exists());
        // each choice goes to `tf prepare`; a rip with the reason
        call(port, "POST", "/grooming/2/40/again", "");
        until(port, "\"state\":\"ready\"");
        std::fs::write(home.join("dev/broken"), "").unwrap();
        for to in ["todo", "backlog", "rip"] {
            call(port, "POST", "/grooming/2/40/accept", to);
            let args = std::fs::read_to_string(home.join("dev/args")).unwrap();
            assert!(args.starts_with(&format!("prepare\n40\n--to\n{to}\n")));
            assert_eq!(args.contains("--why\n3 is done\n"), to == "rip", "{args}");
            // the proposed type is not written by itself
            assert!(args.contains("--task\n") && !args.contains("--bug"));
            assert!(args.contains("--after\n3\n30\n"));
            // it has the tag already
            assert!(!args.contains("-t\n"), "{args}");
        }
        // the owner takes the proposal: it is written, also after one more try
        let edit = "task: 40\ntype: bug\ntitle: x\n\ny";
        assert!(call(port, "POST", "/grooming/2/40/edit", edit).starts_with("HTTP/1.1 200"));
        let json = get(port, "/graph?all=1");
        assert!(json.contains("\"fits\":null") && json.contains("\"type\":\"bug\""));
        call(port, "POST", "/grooming/2/40/again", "");
        until(port, "\"state\":\"ready\"");
        call(port, "POST", "/grooming/2/40/accept", "todo");
        let args = std::fs::read_to_string(home.join("dev/args")).unwrap();
        assert!(args.contains("--bug\n") && !args.contains("--task"));
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn an_open_task_is_groomed_again_with_the_words_of_the_owner() {
        let (home, port) = groomer("regroom");
        let post = |path: &str, body: &str| call(port, "POST", path, body);
        let refused = |path: &str, body: &str| post(path, body).starts_with("HTTP/1.1 409");
        // without words, and with words for a task that is not open
        assert!(refused("/grooming", "10") && refused("/grooming/10/regroom", " "));
        assert!(refused("/grooming/30/regroom", "x") && refused("/grooming/50/regroom", "x"));
        let answer = std::fs::read_to_string(home.join("dev/answer")).unwrap();
        std::fs::write(home.join("dev/answer"), SAID).unwrap();
        std::fs::write(home.join("dev/go"), "").unwrap();
        let said = post("/grooming/10/regroom?model=claude-opus-5-6", "say why");
        assert!(said.ends_with("\r\n\r\nsession 1\n"), "{said}");
        until(port, "\"state\":\"failed\"");
        // the next try still has the words
        std::fs::write(home.join("dev/answer"), answer).unwrap();
        post("/grooming/1/10/again", "");
        let json = until(port, "\"state\":\"ready\"");
        assert!(json.contains("\"backlog\":false") && json.contains("\"todo\":true"));
        for n in [0, 1] {
            let read = std::fs::read_to_string(home.join(format!("dev/in.{n}"))).unwrap();
            assert!(read.contains("state: todo\n"), "{read}");
            assert!(
                read.contains("# What the owner says to it\nsay why\n"),
                "{read}"
            );
        }
        assert!(refused("/grooming/1/10/accept", "backlog"));
        std::fs::write(home.join("dev/broken"), "").unwrap();
        post("/grooming/1/10/accept", "todo");
        let args = std::fs::read_to_string(home.join("dev/args")).unwrap();
        assert!(args.starts_with("prepare\n10\n--to\ntodo\n"), "{args}");
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn the_owner_edits_a_task_that_nobody_has_and_that_is_as_they_saw_it() {
        let (home, port) = groomer("edit");
        let send = |id: u64, title: &str, was: (&str, &str)| {
            let body = serde_json::json!({"title": title, "desc": "why\n## not a task",
                "was_title": was.0, "was_desc": was.1});
            call(port, "POST", &format!("/task/{id}/edit"), &body.to_string())
        };
        let old = ("an old one", "old text");
        for (said, why) in [
            (send(40, " ", old), "one non-empty line"),
            (send(40, "-b", old), "an option"),
            (send(40, "x", ("an old one", "older")), "changed since"),
            (send(10, "x", ("a one", "")), "only a draft"),
            (send(50, "x", ("with a tag", "")), "only a draft"),
            (send(99, "x", old), "no"),
            (call(port, "POST", "/task/40/edit", "x"), "is missing"),
            (call(port, "POST", "/task/40", "x"), "no such request"),
        ] {
            assert!(
                said.starts_with("HTTP/1.1 409") && said.contains(why),
                "{said}"
            );
        }
        assert!(!home.join("dev/args").exists());
        let md = std::fs::read_to_string(home.join("dev/a/.tf/tf.md")).unwrap();
        let after = md.replace("an old one", "my title");
        std::fs::write(home.join("dev/after.md"), after).unwrap();
        let said = send(40, " my title ", old);
        assert!(said.starts_with("HTTP/1.1 200"), "{said}");
        let read = |f: &str| std::fs::read_to_string(home.join("dev").join(f)).unwrap();
        assert_eq!(read("args"), "edit\n40\n--title\nmy title\n-d\n-\n");
        assert_eq!(read("desc"), "why\n\n**not a task**");
        assert!(get(port, "/graph?all=1").contains("my title"));
        // a task that is groomed waits for that
        call(port, "POST", "/grooming", "30");
        assert!(send(30, "x", ("raw words", "")).contains("only a draft"));
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn a_grooming_that_fails_says_why_and_a_play_ends_it() {
        let (home, port) = groomer("groom-fails");
        std::fs::write(home.join("dev/go"), "").unwrap();
        std::fs::write(home.join("dev/answer"), SAID).unwrap();
        call(port, "POST", "/grooming", "30");
        let json = until(port, "\"state\":\"failed\"");
        assert!(json.contains(groom::NOT_GROOMED), "{json}");
        // what was shown of it is gone
        assert!(!json.contains("\"tags\":[\"ui\"],\"after\""), "{json}");
        // the hook is off
        let off = "---\nname: groom\non:\n---\n";
        std::fs::write(home.join(".tf/hook/groom.md"), off).unwrap();
        call(port, "POST", "/grooming/1/30/again", "");
        until(port, "the hook `groom` is switched off");
        // an agent starts on the task: it has a session of its own
        let root = home.join("dev/a").display().to_string();
        let who = format!("Tf-Root: {root}\r\nTf-Claude: {CLAUDE}\r\n");
        assert!(call_as(port, "POST", "/session", "30", &who).starts_with("HTTP/1.1 200"));
        let json = get(port, "/graph?all=1");
        assert!(!json.contains("\"groomings\""), "{json}");
        assert!(json.contains("\"sessions\":[{\"id\":2"), "{json}");
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn a_draft_is_groomed_as_the_first_step_of_the_session_that_plans_it() {
        let (home, port) = groomer("plan-draft");
        let calls = || {
            let all = std::fs::read_dir(home.join("dev")).unwrap().flatten();
            all.filter(|f| f.file_name().to_string_lossy().starts_with("in."))
                .count()
        };
        // a todo is not groomed
        call(port, "POST", "/play", "30 10");
        let json = until(port, "\"tags\":[\"ui\"],\"after\"");
        assert!(json.contains("\"grooms\":[30]"), "{json}");
        assert!(!json.contains("\"groomings\""), "{json}");
        // the agent starts its session, in another order: it is the same grooming
        let root = home.join("dev/a").display().to_string();
        let v: serde_json::Value = serde_json::from_str(&json[json.find('{').unwrap()..]).unwrap();
        let own = v["sessions"][0]["claude"].as_str().unwrap().to_string();
        let who = format!("Tf-Root: {root}\r\nTf-Claude: {own}\r\n");
        assert!(call_as(port, "POST", "/session", "10 30", &who).starts_with("HTTP/1.1 200"));
        let json = get(port, "/graph?all=1");
        assert!(json.contains("\"grooms\":[30]"), "{json}");
        let asks = thread::spawn(move || call(port, "GET", "/plan/1/groomed", ""));
        thread::sleep(Duration::from_millis(100));
        assert!(!asks.is_finished());
        std::fs::write(home.join("dev/go"), "").unwrap();
        let said = asks.join().unwrap();
        for part in [
            "## 30 a clear title\n",
            "type: task (`bug` may fit it better)\n",
            "tags: ui\n",
            "blocked by: 3 a three\n",
            "**Why**",
            "why: 3 is done\n",
            "open: which one? (a | b)\n",
        ] {
            assert!(said.contains(part), "`{part}` in {said}");
        }
        let json = get(port, "/graph?all=1");
        assert!(json.contains("a clear title") && !json.contains("\"grooms\":[30]"));
        assert!(json.contains("\"service\":[["), "{json}");
        assert_eq!(calls(), 1);
        // the word of the agent takes its place
        let own = "task: 30\ntype: task\ntitle: of the agent\n\nx";
        let said = call(port, "POST", "/plan/1/prepare", own);
        assert!(said.starts_with("HTTP/1.1 200"), "{said}");
        let json = get(port, "/graph?all=1");
        assert!(json.contains("of the agent") && !json.contains("a clear title"));
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn a_rework_of_the_agent_stands_and_a_draft_that_is_not_groomed_says_why() {
        let (home, port) = groomer("plan-draft-late");
        let root = home.join("dev/a").display().to_string();
        let who = format!("Tf-Root: {root}\r\nTf-Claude: {CLAUDE}\r\n");
        call_as(port, "POST", "/session", "30", &who);
        until(port, "\"tags\":[\"ui\"],\"after\"");
        let own = "task: 30\ntype: task\ntitle: of the agent\n\nx";
        call_as(port, "POST", "/plan/1/prepare", own, &who);
        std::fs::write(home.join("dev/go"), "").unwrap();
        assert!(call(port, "GET", "/plan/1/groomed", "").contains("a clear title"));
        let json = get(port, "/graph?all=1");
        assert!(json.contains("of the agent") && !json.contains("a clear title"));
        // an answer of no use takes back what was shown of it
        call_as(port, "DELETE", "/session/1", "", &who);
        std::fs::write(home.join("dev/answer"), SAID).unwrap();
        call_as(port, "POST", "/session", "30", &who);
        let said = call(port, "GET", "/plan/1/groomed", "");
        assert!(said.contains(groom::NOT_GROOMED), "{said}");
        let json = get(port, "/graph?all=1");
        assert!(!json.contains("\"tags\":[\"ui\"],\"after\""), "{json}");
        // the hook is off
        call_as(port, "DELETE", "/session/1", "", &who);
        let off = "---\nname: groom\non:\n---\n";
        std::fs::write(home.join(".tf/hook/groom.md"), off).unwrap();
        call_as(port, "POST", "/session", "30", &who);
        let said = call(port, "GET", "/plan/1/groomed", "");
        assert!(said.contains("not groomed: the hook `groom` is switched off"));
        assert!(call(port, "GET", "/plan/10/groomed", "").ends_with("\r\n\r\n"));
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn a_play_does_not_wait_for_the_look_and_the_guess_does() {
        let (home, port) = grooming("groom-late", LOOK);
        call(port, "POST", "/groom", "10");
        until(port, "\"looks\":true");
        let said = call(port, "POST", "/play?to=new", "10");
        assert!(said.contains("session 1\n"), "{said}");
        let guess = thread::spawn(move || call(port, "GET", "/plan/1/guess", ""));
        thread::sleep(Duration::from_millis(100));
        assert!(!guess.is_finished());
        std::fs::write(home.join("dev/go"), "").unwrap();
        assert!(guess.join().unwrap().ends_with("10\tafter 3 a three\n"));
        until(port, "for the planning: Sonnet 5.6");
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn a_plan_that_waits_has_the_model_for_its_implementation() {
        let (home, port) = grooming("advice", LOOK);
        let root = home.join("dev/a").display().to_string();
        let who = format!("Tf-Root: {root}\r\nTf-Claude: {CLAUDE}\r\n");
        call_as(port, "POST", "/session", "10", &who);
        let _page = page(port);
        let hook = {
            let who = who.clone();
            thread::spawn(move || plan_hook(port, "/hook", EXIT, &who))
        };
        until(port, "\"looks\":true");
        std::fs::write(home.join("dev/go"), "").unwrap();
        let json = until(port, "\"advice\":{\"model\":\"claude-sonnet-5-6\"");
        assert!(json.contains("for the implementation: Sonnet 5.6 · small · one place"));
        let read = std::fs::read_to_string(home.join("dev/in.0")).unwrap();
        assert!(
            read.starts_with("point: planned\n\n# The models\n"),
            "{read}"
        );
        // the saved plan has it too; an answer that is no recommendation is a failure of the hook
        call(port, "POST", "/plan/1/save", "");
        hook.join().unwrap();
        crate::plan::save(port, &index::tf_md(Path::new(&root)), CLAUDE).unwrap();
        let json = until(port, "\"planned\":[{\"id\":1");
        assert!(json.contains("\"advice\":{"), "{json}");
        std::fs::write(home.join("dev/answer"), SAID).unwrap();
        call(port, "POST", "/groom", "3");
        until(port, "\"failed\":\"its answer names no size");
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn a_play_names_the_model_of_its_agent_and_an_unknown_one_is_refused() {
        let script = "echo \"$4\" >> ../said; while [ ! -f ../go ]; do sleep 0.02; done";
        let (home, port) = disk("model", script);
        for bad in ["opus-9", "x;id", "--tools"] {
            let said = call(port, "POST", &format!("/play?to=new&model={bad}"), "7");
            assert!(said.starts_with("HTTP/1.1 400"), "{said}");
        }
        assert!(call(port, "POST", "/plan/7/implement", "opus-9").starts_with("HTTP/1.1 400"));
        call(port, "POST", "/play?to=new&model=claude-sonnet-5-6", "7");
        until(port, "\"model\":\"Sonnet 5.6\"");
        let said = || std::fs::read_to_string(home.join("dev/said")).unwrap_or_default();
        let has = |n: usize| {
            (0..500).any(|_| {
                thread::sleep(Duration::from_millis(10));
                said().lines().count() == n
            })
        };
        assert!(has(1));
        call(port, "POST", "/play?to=new", "3");
        let json = until(port, "\"model\":\"Opus 5.6\"");
        // the page has the list, the default first
        assert!(json.contains("\"models\":[{"));
        assert!(json.find("claude-opus-5-6") < json.find("claude-fable-5-2"));
        assert!(has(2));
        assert_eq!(said(), "claude-sonnet-5-6\nclaude-opus-5-6\n");
        std::fs::write(home.join("dev/go"), "").unwrap();
        std::fs::remove_dir_all(home).unwrap();
    }

    /// Plans the tasks 10 and 7 as the conversation `CLAUDE`, starts the plan with the words `with`,
    /// and does what the hook of the agent does. Returns the reply of the ui.
    fn start_a_plan(home: &Path, port: u16, with: &str) -> String {
        let root = home.join("dev/a");
        let who = format!("Tf-Root: {}\r\nTf-Claude: {CLAUDE}\r\n", root.display());
        let id = call_as(port, "POST", "/session", "10 7", &who);
        let id = id.rsplit('\n').next().unwrap();
        let page = page(port);
        let hook = thread::spawn(move || plan_hook(port, "/hook", EXIT, &who));
        until(port, "\"approve\":true");
        let said = call(port, "POST", &format!("/plan/{id}/start"), with);
        assert!(said.starts_with("HTTP/1.1 200"), "{said}");
        let reply = hook.join().unwrap();
        if reply.ends_with(r#"{"save":true}"#) {
            crate::plan::save(port, &index::tf_md(&root), CLAUDE).unwrap();
        }
        drop(page);
        reply
    }

    #[test]
    fn a_plan_started_with_another_model_goes_to_a_new_agent_in_a_new_session() {
        let script =
            "echo \"$2 $4 $6\" > ../said; while [ ! -f go ]; do sleep 0.02; done; exit $(cat go)";
        let (home, port) = disk("switch", script);
        // what was said while it was planned
        let dir = home.join(".claude/projects/-p");
        std::fs::create_dir_all(&dir).unwrap();
        let line = "{\"type\":\"user\",\"timestamp\":\"2026-10-18T11:00:01Z\",\"origin\":{\"kind\":\"human\"},\"message\":{\"content\":\"plan it\"}}\n";
        std::fs::write(dir.join(format!("{CLAUDE}.jsonl")), line).unwrap();
        // no model: the terminal goes on with its own
        assert!(start_a_plan(&home, port, "").ends_with(r#"{"start":true}"#));
        call(port, "DELETE", "/session/1", "");
        assert!(!home.join("dev/said").exists());
        until(port, "\"log\":1");
        // a terminal has no model the ui knows: any other is a new agent
        assert!(start_a_plan(&home, port, "claude-haiku-5-5").ends_with(r#"{"save":true}"#));
        let json = until(port, "\"state\":\"implementing\"");
        assert!(json.contains("\"planned\":[]"), "{json}");
        let card = json.split("\"sessions\":[").nth(1).unwrap();
        let card = card.split("\"history\":[").next().unwrap();
        assert!(card.contains("\"id\":10,"), "{card}");
        assert!(card.contains("\"model\":\"Haiku 5.5\"") && card.contains("\"plan\":\"do it"));
        assert!(!card.contains(CLAUDE), "{card}");
        let said = || std::fs::read_to_string(home.join("dev/said")).unwrap_or_default();
        while said().is_empty() {
            thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(said(), "/tf -p 2 claude-haiku-5-5 auto\n");
        std::fs::write(home.join("dev/a/go"), "0").unwrap();
        until(port, "\"state\":\"done\"");
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn a_session_keeps_the_log_and_the_use_of_its_planning_in_another_conversation() {
        let file = store::TempDb::new("planned");
        let mut st = State::new(vec![src(P, DOC)], None, no_start());
        st.keep_in(Store::open(&file.0).unwrap()).unwrap();
        let say = |pos: u64, at: u64, text: &str| Entry {
            pos,
            at,
            kind: Said::Owner,
            head: String::new(),
            text: text.into(),
        };
        let used = |pos: u64, planning: bool, out: u64| Usage {
            id: pos.to_string(),
            pos,
            planning,
            secs: 1,
            fresh: 0,
            cached: 0,
            out,
            model: "x".into(),
            cost: None,
            skill: String::new(),
        };
        st.begin(&[2], None, None, Some(OTHER)).unwrap();
        let ended = now() - 100;
        st.sessions[0].parts = vec![Part {
            claude: CLAUDE.into(),
            first: 0,
            last: store::END,
            ended,
            again: ended,
            done: 0,
        }];
        // the conversation that planned it goes on with another session
        st.begin(&[5], None, None, Some(CLAUDE)).unwrap();
        let both = [say(1, ended - 9, "plan it"), say(5, ended + 9, "next")];
        st.log(CLAUDE, &both, &[used(2, true, 7), used(6, true, 100)], &[]);
        st.log(
            OTHER,
            &[say(1, ended + 5, "do it")],
            &[used(2, false, 30)],
            &[],
        );
        let texts = |st: &State, session: u64| -> Vec<String> {
            let s = st.sessions.iter().find(|s| s.id == session).unwrap();
            let said = st.said(s).unwrap();
            said.into_iter().map(|e| e.text).collect()
        };
        assert_eq!(texts(&st, 1), ["plan it", "do it"]);
        assert_eq!(texts(&st, 2), ["next"]);
        let outs = |st: &State, session: u64| {
            st.stats[&session]
                .clone()
                .map(|r| r[..].iter().map(|u| u.out).sum::<u64>())
        };
        assert_eq!((outs(&st, 1), outs(&st, 2)), ([7, 30], [100, 0]));
        // it stays when its agent starts again, and in the next server
        st.begin(&[2], None, None, Some(OTHER)).unwrap();
        assert_eq!(texts(&st, 1), ["plan it", "do it"]);
        st.persist();
        let mut again = State::new(vec![src(P, DOC)], None, no_start());
        again.keep_in(Store::open(&file.0).unwrap()).unwrap();
        assert_eq!(texts(&again, 1), ["plan it", "do it"]);
        // what goes with it is its own part only
        let s = again.sessions.iter().find(|s| s.id == 1).cloned().unwrap();
        again.drop_log(&s);
        assert_eq!(texts(&again, 2), ["next"]);
    }

    #[test]
    fn a_start_with_another_model_that_is_refused_leaves_the_plan_saved() {
        let (home, port) = disk("switch-no", "sleep 5");
        let root = home.join("dev/a").display().to_string();
        let who = format!("Tf-Root: {root}\r\nTf-Claude: {CLAUDE}\r\n");
        call_as(port, "POST", "/session", "10 7", &who);
        let page = page(port);
        let hook = {
            let who = who.clone();
            thread::spawn(move || plan_hook(port, "/hook", EXIT, &who))
        };
        until(port, "\"approve\":true");
        assert!(call(port, "POST", "/plan/1/start", "opus-9").starts_with("HTTP/1.1 400"));
        call(port, "POST", "/plan/1/start", "claude-sonnet-5-6");
        hook.join().unwrap();
        // another session starts to implement a task of it, before the plan is written
        let other = format!("Tf-Root: {root}\r\nTf-Claude: {OTHER}\r\n");
        call_as(port, "POST", "/session", "3", &other);
        call_as(port, "POST", "/session/2/update", "3 working", &other);
        crate::plan::save(port, &index::tf_md(Path::new(&root)), CLAUDE).unwrap();
        let json = until(port, "\"refused\":\"");
        assert!(json.contains("\"planned\":[{\"id\":1"), "{json}");
        assert!(!json.contains("\"agent\":"), "{json}");
        drop(page);
        std::fs::remove_dir_all(home).unwrap();
    }

    /// Another conversation than `CLAUDE`.
    const OTHER: &str = "11111111-2222-4333-8444-555555555555";

    #[test]
    fn a_session_says_whether_an_agent_may_go_on_with_it_or_why_not() {
        let mut st = State::new(vec![src(P, DOC)], None, no_start());
        st.begin(&[2], None, None, Some(CLAUDE)).unwrap();
        let takes = |st: &State| {
            let of = st.sessions.iter().find(|s| s.id == 1).unwrap();
            st.takes(of)
        };
        let no = |why: &str| Err(why.to_string());
        assert_eq!(takes(&st), no("it runs in a terminal"));
        // it ended: its conversation must be there to go on with
        st.end(1).unwrap();
        assert_eq!(takes(&st), no("its conversation is not on this machine"));
        st.transcripts.insert(CLAUDE.into());
        assert_eq!(takes(&st), Ok(()));
        // its conversation went on to another session
        st.begin(&[4], None, None, Some(CLAUDE)).unwrap();
        assert_eq!(takes(&st), no("its conversation works the session 2"));
        st.sessions.last_mut().unwrap().title = "the small one".into();
        assert_eq!(
            takes(&st),
            no("its conversation works the session the small one")
        );
        st.end(2).unwrap();
        // an agent of the server: it works, it has ended, the owner took it over
        st.runs.push(Run {
            n: 7,
            agent: "claude".into(),
            state: RunState::Planning,
            log: PathBuf::new(),
            note: String::new(),
            model: String::new(),
        });
        st.reopen(1, &[2], Some(7), Some(CLAUDE));
        for state in [RunState::Planning, RunState::Ready, RunState::Implementing] {
            st.runs[0].state = state;
            assert_eq!(takes(&st), no("its agent works now"));
        }
        for state in [RunState::Done, RunState::Stopped, RunState::Failed] {
            st.runs[0].state = state;
            assert_eq!(takes(&st), Ok(()));
        }
        st.runs[0].note = IN_TERMINAL.into();
        assert_eq!(takes(&st), no("it runs in a terminal"));
        (st.runs[0].state, st.runs[0].note) = (RunState::Resumed, String::new());
        assert_eq!(takes(&st), no("it runs in a terminal"));
        // the page has the answer, and none for a session with no task and for a saved plan
        st.render();
        assert!(st.all.contains("\"busy\":\"it runs in a terminal\""));
        assert!(st
            .all
            .contains("\"busy\":\"its conversation works the session 1\""));
        let s = st.sessions.iter_mut().find(|s| s.id == 1).unwrap();
        s.claude = None;
        assert_eq!(takes(&st), no("its Claude Code session is not known"));
    }

    #[test]
    fn a_session_that_runs_again_keeps_its_id_its_tasks_and_its_words() {
        // 4 blocks 5
        let mut st = State::new(vec![src(P, DOC)], None, no_start());
        st.begin(&[2, 5], None, None, Some(CLAUDE)).unwrap();
        st.update(1, "2 done").unwrap();
        st.sessions[0].title = "two".into();
        st.end(1).unwrap();
        // the agent of the same conversation starts with an open task of it, and its blocker joins
        assert_eq!(st.begin(&[4, 5], None, None, Some(CLAUDE)), Ok(1));
        let ids = |st: &State| st.sessions[0].tasks.iter().map(|t| t.0).collect::<Vec<_>>();
        assert_eq!((st.sessions.len(), ids(&st)), (1, vec![2, 4, 5]));
        let s = &st.sessions[0];
        assert_eq!((s.title.as_str(), s.tasks[0].1), ("two", Status::Done));
        assert_eq!(s.parts.len(), 1);
        assert_eq!((&s.parts[0].claude[..], s.parts[0].done), (CLAUDE, 1));
        // what was done before is no work of this run
        assert!(!implements(s, &[], &[]));
        // the same agent starts again: nothing new, and only its id means it
        assert_eq!(st.begin(&[5], None, None, Some(CLAUDE)), Ok(1));
        assert_eq!((st.sessions.len(), ids(&st)), (1, vec![2, 5, 4]));
        assert_eq!(
            (st.meant(1, Some(CLAUDE)).ok(), st.meant(1, None).ok()),
            (Some(1), Some(1))
        );
        assert!(st.update(5, "5 working").is_err(), "a task is no session");
        st.update(1, "5 working").unwrap();
        assert!(implements(&st.sessions[0], &[], &[]));
        // its agent works other tasks: they get a session, and this one rests with its own
        assert_eq!(st.begin(&[8], None, None, Some(CLAUDE)), Ok(2));
        assert!(st.sessions[0].ended.is_some());
        // the file says what is open, not the agent
        assert_eq!(st.open_of(&st.sessions[0]), [2, 5, 4]);
    }

    #[test]
    fn a_task_of_another_session_and_one_nobody_planned_are_refused() {
        let mut st = State::new(vec![src(P, DOC)], None, no_start());
        st.begin(&[2], None, None, Some(CLAUDE)).unwrap();
        st.begin(&[5], None, None, Some(OTHER)).unwrap();
        let before = st.sessions.clone();
        let no = |r: Result<(), No>, why: &str| match r {
            Err(No::Refused(text)) => assert!(text.contains(why), "{text}"),
            other => panic!("{other:?}"),
        };
        no(
            st.update(1, "add 5"),
            "running session 2 of another agent has the task 5",
        );
        no(st.update(1, "add 7"), "is not of the session 1");
        no(
            st.begin(&[2, 7], None, None, Some(CLAUDE)).map(|_| ()),
            "7 is not of the session 1",
        );
        // the tasks of an agent that works are not taken by another one
        no(
            st.begin(&[2], None, None, Some(OTHER)).map(|_| ()),
            "of another agent",
        );
        let third = Some("33333333-2222-4333-8444-555555555555");
        no(
            st.begin(&[2], None, None, third).map(|_| ()),
            "of another agent",
        );
        assert_eq!(st.sessions, before);
        // an open blocker joins, and what the plan wrote is of the session at once
        st.update(2, "add 4").unwrap();
        st.plan_committed(1, None, "7");
        assert_eq!(
            st.sessions[0].tasks,
            [(2, Status::Pending), (7, Status::Pending)]
        );
        // the end of the agent keeps the tasks, the one of the owner lets them go
        st.end(1).unwrap();
        assert_eq!(st.open_of(&st.sessions[0]), [2, 7]);
        assert_eq!(st.noplay(7), None);
        st.end_from_the_page(1).unwrap();
        assert!(st.open_of(&st.sessions[0]).is_empty());
        assert_eq!(st.block(&st.sessions[0]), Block::History);
        assert_eq!(st.begin(&[7], None, None, third), Ok(3));
    }

    #[test]
    fn the_log_of_a_session_that_ran_again_has_both_runs_and_the_one_between_its_own() {
        let file = store::TempDb::new("parts");
        let mut st = State::new(vec![src(P, DOC)], None, no_start());
        st.keep_in(Store::open(&file.0).unwrap()).unwrap();
        let say = |st: &mut State, pos: u64, kind: Said, text: &str| {
            let head = String::new();
            let text = text.to_string();
            let at = pos * 10;
            let said = Entry {
                pos,
                at,
                kind,
                head,
                text,
            };
            let used = Usage {
                id: pos.to_string(),
                pos,
                secs: 1,
                fresh: 1000,
                out: pos,
                model: "opus-5-6".into(),
                ..Usage::default()
            };
            st.log(CLAUDE, &[said], &[used], &[]);
        };
        let texts = |st: &State, session: u64| {
            let s = st.sessions.iter().find(|s| s.id == session).unwrap();
            let log = st.said(s).unwrap();
            log.into_iter().map(|e| e.text).collect::<Vec<_>>()
        };
        let ended = |st: &mut State, session: u64, at: u64| {
            st.end(session).unwrap();
            let s = st.sessions.iter_mut().find(|s| s.id == session).unwrap();
            s.ended = Some(at);
        };
        st.begin(&[2], None, None, Some(CLAUDE)).unwrap();
        say(&mut st, 1, Said::Owner, "a");
        say(&mut st, 2, Said::Agent, "a is done");
        ended(&mut st, 1, 25);
        say(&mut st, 3, Said::Owner, "b");
        st.begin(&[5], None, None, Some(CLAUDE)).unwrap();
        ended(&mut st, 2, 35);
        say(&mut st, 4, Said::Agent, "b is done");
        st.reopen(1, &[2], None, Some(CLAUDE));
        // the clock of the test
        st.sessions.last_mut().unwrap().parts[0].again = 45;
        say(&mut st, 5, Said::Owner, "a again");
        say(&mut st, 6, Said::Agent, "more");
        let both = ["a", "a is done", "a again", "more"];
        assert_eq!(texts(&st, 1), both);
        assert_eq!(texts(&st, 2), ["b", "b is done"]);
        assert_eq!((st.logs[&1], st.logs[&2]), (4, 2));
        let out = |st: &State, session: u64| st.stats[&session][1][0].out;
        assert_eq!((out(&st, 1), out(&st, 2)), (1 + 2 + 5 + 6, 3 + 4));
        assert_eq!((st.sizes[&1], st.sizes[&2]), (1006, 1006));
        // it ends, and runs again at once: nothing was said between
        ended(&mut st, 1, 65);
        assert_eq!(texts(&st, 1), both);
        st.reopen(1, &[2], None, Some(CLAUDE));
        st.sessions.last_mut().unwrap().parts[1].again = 66;
        assert_eq!(texts(&st, 1), both);
        say(&mut st, 7, Said::Owner, "third");
        assert_eq!(texts(&st, 1).len(), 5);
        assert_eq!(texts(&st, 2).len(), 2);
        // the next server has the same
        st.persist();
        let mut again = State::new(vec![src(P, DOC)], None, no_start());
        again.keep_in(Store::open(&file.0).unwrap()).unwrap();
        assert_eq!(texts(&again, 1), texts(&st, 1));
        // the one between goes: only its own log goes with it
        let five = again.sessions.iter().position(|s| s.id == 2).unwrap();
        let five = again.sessions[five].clone();
        again.drop_log(&five);
        assert!(texts(&again, 2).is_empty());
        assert_eq!(texts(&again, 1), texts(&st, 1));
    }

    #[test]
    fn a_saved_plan_goes_on_in_its_conversation_only_when_that_may() {
        let script = "[ \"$1\" = agents ] && { cat \"$(dirname \"$0\")/../dev/open\"; exit; }; echo \"$2 $6 $7 $8 in $(basename \"$PWD\")\" >> ../said; while [ ! -f ../go ]; do sleep 0.02; done; exit $(cat ../go)";
        let (home, port) = disk("goes-on", script);
        save_a_plan(&home, port);
        let root = home.join("dev/a").display().to_string();
        let who = format!("Tf-Root: {root}\r\nTf-Claude: {CLAUDE}\r\n");
        until(port, "\"busy\":\"its conversation is not on this machine\"");
        let on = || call(port, "POST", "/plan/1/implement", "on");
        assert!(on().ends_with("not on this machine"));
        let logs = home.join(".claude/projects/x");
        std::fs::create_dir_all(&logs).unwrap();
        let said = format!("{{\"cwd\":\"{root}\"}}\n");
        std::fs::write(logs.join(format!("{CLAUDE}.jsonl")), said).unwrap();
        until(port, "\"takes\":true");
        // Claude Code says that a terminal has it open: the server alone cannot know
        let open = format!(r#"[{{"sessionId":"{CLAUDE}","pid":2,"kind":"interactive"}}]"#);
        std::fs::write(home.join("dev/open"), open).unwrap();
        let no = on();
        assert!(
            no.starts_with("HTTP/1.1 409") && no.contains("open in a terminal"),
            "{no}"
        );
        std::fs::write(home.join("dev/open"), "[]").unwrap();
        assert!(on().ends_with("started claude"));
        let json = until(port, "\"busy\":\"its agent works now\"");
        assert!(json.contains("\"sessions\":[{\"id\":1,"), "{json}");
        assert!(json.contains("\"history\":[],\"planned\":[]"), "{json}");
        let said = call_as(port, "POST", "/session", "10 7", &who);
        assert!(said.ends_with("\r\n\r\n1"), "{said}");
        // it fails: the plan waits on the same card, and the next one is a fresh agent
        std::fs::write(home.join("dev/go"), "3").unwrap();
        let json = until(port, "\"state\":\"failed\"");
        assert!(json.contains("\"planned\":[{\"id\":1,"), "{json}");
        std::fs::remove_file(home.join("dev/go")).unwrap();
        assert!(call(port, "POST", "/plan/1/implement", "fresh").ends_with("started claude"));
        until(port, "\"state\":\"implementing\"");
        std::fs::write(home.join("dev/go"), "0").unwrap();
        until(port, "\"state\":\"done\"");
        let said = std::fs::read_to_string(home.join("dev/said")).unwrap();
        let (first, second) = said.split_once('\n').unwrap();
        assert_eq!(first, format!("/tf -p 1 auto --resume {CLAUDE} in a"));
        assert!(
            second.starts_with("/tf -p 2 auto --session-id "),
            "{second}"
        );
        assert!(!second.contains(CLAUDE), "{second}");
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn what_an_agent_leaves_is_its_branch_and_what_it_did_not_commit() {
        let dir = std::env::temp_dir().join(format!("tf-ui-left-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let git = |args: &[&str]| {
            let mut git = Command::new("git");
            git.args(["-c", "user.name=a", "-c", "user.email=a@b"])
                .args(args);
            assert!(git.current_dir(&dir).output().unwrap().status.success());
        };
        assert_eq!(left_in(&dir), None);
        git(&["init", "-b", "the-work"]);
        let said = || left_in(&dir).unwrap();
        assert_eq!(said(), "the branch the-work, nothing uncommitted");
        std::fs::write(dir.join("a"), "a").unwrap();
        assert_eq!(said(), "the branch the-work, 1 file not committed");
        git(&["add", "a"]);
        git(&["commit", "-m", "a"]);
        assert_eq!(said(), "the branch the-work, nothing uncommitted");
        std::fs::write(dir.join("a"), "b").unwrap();
        std::fs::write(dir.join("b"), "b").unwrap();
        assert_eq!(said(), "the branch the-work, 2 files not committed");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_session_whose_agent_failed_is_continued_or_restarted() {
        let script = "[ \"$1\" = agents ] && { cat \"$(dirname \"$0\")/../dev/open\"; exit; }; echo \"$2 $6 $7 $8\" >> ../said; while [ ! -f ../go ]; do sleep 0.02; done; c=$(cat ../go); rm ../go; exit $c";
        let (home, port) = disk("failed", script);
        std::fs::write(home.join("dev/open"), "[]").unwrap();
        save_a_plan(&home, port);
        let git = Command::new("git")
            .args(["init", "-b", "half-done"])
            .current_dir(home.join("dev/a"))
            .output();
        assert!(git.unwrap().status.success());
        let ask = |path: &str| call(port, "POST", path, "");
        let fail = |json: &str| {
            let failed = json.matches("\"left\":[").count();
            std::fs::write(home.join("dev/go"), "3").unwrap();
            until_times(port, "\"left\":[", failed + 1)
        };
        let said = || -> Vec<String> {
            let said = std::fs::read_to_string(home.join("dev/said")).unwrap();
            said.lines().map(str::to_string).collect()
        };
        // one that did not fail has neither way
        for what in ["continue", "restart"] {
            let no = ask(&format!("/session/1/{what}"));
            assert!(
                no.starts_with("HTTP/1.1 409") && no.contains("did not fail"),
                "{no}"
            );
        }
        assert!(ask("/plan/1/implement").ends_with("started claude"));
        let json = until(port, "\"state\":\"implementing\"");
        let id = json.split("\"sessions\":[{\"id\":").nth(1).unwrap();
        let id = id.split(',').next().unwrap().to_string();
        let json = fail(&json);
        let left = "\"left\":[\"dev/a: the branch half-done, 1 file not committed\"]";
        assert!(json.contains(left), "{json}");
        assert!(json.contains("\"saved\":{\"changed\":[]}"), "{json}");
        let show = call(port, "GET", &format!("/plan/{id}/saved"), "");
        let (note, plan) = (
            show.find("the branch half-done").unwrap(),
            show.find("\ndo it\n").unwrap(),
        );
        assert!(show.contains("It ended so: ") && note < plan, "{show}");
        // its conversation is not on this machine, then a terminal has it
        let on = format!("/session/{id}/continue");
        let no = ask(&on);
        assert!(
            no.starts_with("HTTP/1.1 409") && no.contains("not on this machine"),
            "{no}"
        );
        let uuid = said()[0].rsplit(' ').next().unwrap().to_string();
        let logs = home.join(".claude/projects/x");
        std::fs::create_dir_all(&logs).unwrap();
        let line = format!("{{\"cwd\":\"{}\"}}\n", home.join("dev/a").display());
        std::fs::write(logs.join(format!("{uuid}.jsonl")), line).unwrap();
        until(port, "\"takes\":true");
        let open = format!(r#"[{{"sessionId":"{uuid}","pid":2,"kind":"interactive"}}]"#);
        std::fs::write(home.join("dev/open"), open).unwrap();
        assert!(ask(&on).contains("open in a terminal"));
        std::fs::write(home.join("dev/open"), "[]").unwrap();
        // the same session goes on in the same conversation
        let yes = ask(&on);
        assert!(yes.ends_with("started claude"), "{yes}");
        let json = until(port, "\"state\":\"implementing\"");
        assert!(
            json.contains(&format!("\"sessions\":[{{\"id\":{id},")),
            "{json}"
        );
        assert!(!json.contains("\"left\":["), "{json}");
        assert!(ask(&on).contains("did not fail"));
        // it fails again, and a fresh agent has the plan in a session of its own
        fail(&json);
        let yes = ask(&format!("/session/{id}/restart"));
        assert!(yes.ends_with("started claude"), "{yes}");
        let json = until(port, "\"state\":\"implementing\"");
        assert!(
            !json.contains(&format!("\"sessions\":[{{\"id\":{id},")),
            "{json}"
        );
        assert!(!json.contains("\"left\":["), "{json}");
        fail(&json);
        let said = said();
        assert_eq!(said.len(), 3, "{said:?}");
        assert_eq!(said[1], format!("continue auto --resume {uuid}"));
        assert!(said[2].starts_with("/tf -p ") && said[2].contains(" auto --session-id "));
        assert!(!said[2].contains(&uuid));
        // the next server knows that it failed
        let port = disk_server(&home, no_start());
        let json = until(port, left);
        // the owner lets it go: nothing is left to go on with
        let id = json.split("\"planned\":[{\"id\":").nth(1).unwrap();
        let id = id.split(',').next().unwrap();
        assert!(call(port, "POST", &format!("/plan/{id}/discard"), "").starts_with("HTTP/1.1 200"));
        assert!(!get(port, "/graph?all=1").contains("\"left\":["));
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn an_agent_that_failed_while_it_planned_plans_again() {
        let script = "[ \"$1\" = agents ] && { echo '[]'; exit; }; echo \"$2 $6 $7 $8\" >> ../said; while [ ! -f ../go ]; do sleep 0.02; done; c=$(cat ../go); rm ../go; exit $c";
        let (home, port) = disk("failed-plan", script);
        let said = || std::fs::read_to_string(home.join("dev/said")).unwrap();
        call(port, "POST", "/play", "7");
        until(port, "\"state\":\"planning\"");
        for _ in 0..1500 {
            if home.join("dev/said").is_file() && said().ends_with('\n') {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let uuid = said().trim().rsplit(' ').next().unwrap().to_string();
        let logs = home.join(".claude/projects/x");
        std::fs::create_dir_all(&logs).unwrap();
        let line = format!("{{\"cwd\":\"{}\"}}\n", home.join("dev/a").display());
        std::fs::write(logs.join(format!("{uuid}.jsonl")), line).unwrap();
        // what it proposed is there again when it goes on
        let add = crate::plan::add_body("first", &[], &["7".into()], "why");
        let who = format!(
            "Tf-Root: {}\r\nTf-Claude: {uuid}\r\n",
            home.join("dev/a").display()
        );
        assert!(call_as(port, "POST", "/plan/1/add", &add, &who).starts_with("HTTP/1.1 200"));
        std::fs::write(home.join("dev/go"), "3").unwrap();
        // nothing was implemented, so nothing is said of the repositories
        let json = until(port, "\"left\":[]");
        assert!(
            !json.contains("\"saved\"") && !json.contains("\"title\":\"first\""),
            "{json}"
        );
        until(port, "\"takes\":true");
        assert!(call(port, "POST", "/session/1/continue", "").ends_with("started claude"));
        let json = until(port, "\"state\":\"planning\"");
        assert!(json.contains("\"title\":\"first\""), "{json}");
        std::fs::write(home.join("dev/go"), "3").unwrap();
        until(port, "\"left\":[]");
        let yes = call(port, "POST", "/session/1/restart", "");
        assert!(yes.starts_with("HTTP/1.1 200"), "{yes}");
        until(port, "\"state\":\"planning\"");
        std::fs::write(home.join("dev/go"), "0").unwrap();
        until(port, "\"state\":\"stopped\"");
        let said = said();
        let said: Vec<&str> = said.lines().collect();
        assert_eq!(said[1], format!("continue plan --resume {uuid}"));
        assert!(
            said[2].starts_with("/tf -t 7 plan --session-id "),
            "{said:?}"
        );
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn an_approved_plan_is_kept_until_its_session_ends() {
        let mut st = State::new(vec![src(P, DOC)], None, no_start());
        st.begin(&[2], None, None, Some(CLAUDE)).unwrap();
        let id = st.sessions[0].id;
        let marks = st.marks_of(id);
        st.sessions[0].saved = Some(Saved {
            text: "do it".into(),
            marks,
        });
        assert!(!st.sessions[0].is_planned());
        st.fail(id, vec!["it broke".into(), "a: the branch x".into()]);
        let s = &st.sessions[0];
        assert!(s.is_planned() && failed(s, &st.sessions));
        assert!(st.failed_of(id).is_ok());
        // a session that begins with the task has what was left for its agent, and did not fail itself
        st.begin(&[2], None, None, None).unwrap();
        assert!(st.failed_of(id).is_err());
        let now = st.sessions.iter().find(|s| s.ended.is_none()).unwrap();
        assert_eq!(now.left.len(), 2);
        let id = now.id;
        st.end(id).unwrap();
        let s = st.sessions.iter().find(|s| s.id == id).unwrap();
        assert!(s.saved.is_none() && s.left.is_empty());
    }

    #[test]
    fn what_is_said_after_the_end_is_of_that_session_until_the_next_one_begins() {
        let file = crate::store::TempDb::new("talked");
        let mut st = State::new(vec![src(P, DOC)], None, no_start());
        st.keep_in(Store::open(&file.0).unwrap()).unwrap();
        let mut pos = 0;
        let mut say = |st: &mut State, at: u64, kind: Said, text: &str| {
            pos += 1;
            let said = Entry {
                pos,
                at,
                kind,
                head: String::new(),
                text: text.into(),
            };
            st.log(CLAUDE, &[said], &[], &[]);
        };
        let texts = |st: &State, session: u64| {
            let s = st.sessions.iter().find(|s| s.id == session).unwrap();
            let log = st.said(s).unwrap();
            log.into_iter().map(|e| e.text).collect::<Vec<_>>()
        };
        let set = |st: &mut State, session: u64, ended: u64, talked: Option<u64>| {
            let s = st.sessions.iter_mut().find(|s| s.id == session).unwrap();
            (s.ended, s.talked) = (Some(ended), talked);
        };
        st.begin(&[2], None, None, Some(CLAUDE)).unwrap();
        say(&mut st, 10, Said::Owner, "do it");
        st.end(1).unwrap();
        set(&mut st, 1, 20, None);
        say(&mut st, 30, Said::Owner, "why so?");
        // with no hook that says it the words are of nobody yet
        assert_eq!(texts(&st, 1), ["do it"]);
        st.hooked(CLAUDE, Path::new(P), Event::Prompt { plan: false });
        assert!(st.sessions[0].talked.is_some());
        set(&mut st, 1, 20, Some(28));
        say(&mut st, 31, Said::Agent, "because");
        say(&mut st, 40, Said::Owner, "and the other one?");
        let all = ["do it", "why so?", "because", "and the other one?"];
        assert_eq!(texts(&st, 1), all);
        // the last words began another session: they are its own
        set(&mut st, 1, 20, Some(38));
        st.begin(&[5], None, None, Some(CLAUDE)).unwrap();
        assert_eq!(texts(&st, 1), all[..3]);
        assert_eq!(texts(&st, 2), all[3..]);
        st.end(2).unwrap();
        assert_eq!(texts(&st, 1), all[..3]);
        // the conversation goes on in the last session of it only
        let of = |st: &State, id: u64| st.sessions.iter().find(|s| s.id == id).unwrap().clone();
        let no = st.talks(&of(&st, 1)).unwrap_err();
        assert!(no.contains("went on in the session 2"), "{no}");
        // the next server knows it
        st.persist();
        let mut again = State::new(vec![src(P, DOC)], None, no_start());
        again.keep_in(Store::open(&file.0).unwrap()).unwrap();
        assert_eq!(of(&again, 1).talked, Some(38));
        assert_eq!(texts(&again, 1), all[..3]);
    }

    #[test]
    fn a_session_that_runs_again_keeps_what_was_said_after_its_end() {
        let file = crate::store::TempDb::new("talked-again");
        let mut st = State::new(vec![src(P, DOC)], None, no_start());
        st.keep_in(Store::open(&file.0).unwrap()).unwrap();
        let mut pos = 0;
        let mut say = |st: &mut State, at: u64, text: &str| {
            pos += 1;
            let said = Entry {
                pos,
                at,
                kind: Said::Owner,
                head: String::new(),
                text: text.into(),
            };
            st.log(CLAUDE, &[said], &[], &[]);
        };
        st.begin(&[2], None, None, Some(CLAUDE)).unwrap();
        say(&mut st, 10, "do it");
        st.end(1).unwrap();
        st.sessions[0].ended = Some(20);
        st.sessions[0].talked = Some(28);
        say(&mut st, 30, "why so?");
        st.reopen(1, &[2], None, Some(CLAUDE));
        assert_eq!((st.sessions[0].talked, st.sessions[0].ended), (None, None));
        say(&mut st, now() + 5, "go on");
        let s = st.sessions[0].clone();
        let log: Vec<String> = st.said(&s).unwrap().into_iter().map(|e| e.text).collect();
        assert_eq!(log, ["do it", "why so?", "go on"]);
    }

    #[test]
    fn the_owner_talks_to_a_session_that_ended_and_new_tasks_are_attached_to_it() {
        // an answer waits for the file `go`; what an agent of a play got is in `said`
        let script = "[ \"$1\" = agents ] && { echo '[]'; exit; }; [ -z \"$TF_TALK\" ] && { echo \"$2 $6 $7 $8\" >> ../said; exec sleep 5; }; echo \"$* | $(cat)\" >> ../talked; while [ ! -f ../go ]; do sleep 0.02; done; c=$(cat ../go); rm ../go; echo; echo it broke; exit $c";
        let (home, port) = disk("talk", script);
        let root = home.join("dev/a").display().to_string();
        let who = format!("Tf-Root: {root}\r\nTf-Claude: {CLAUDE}\r\n");
        let logs = home.join(".claude/projects/x");
        std::fs::create_dir_all(&logs).unwrap();
        let line = format!("{{\"cwd\":\"{root}\"}}\n");
        std::fs::write(logs.join(format!("{CLAUDE}.jsonl")), line).unwrap();
        call_as(port, "POST", "/session", "10 7", &who);
        let talk = |words: &str| call(port, "POST", "/session/1/talk", words);
        assert!(talk("hi").contains("did not end"));
        call_as(port, "DELETE", "/session/1", "", &who);
        until(port, "\"talks\":true");
        assert!(talk(" ").contains("the message is empty"));
        // the words reach the agent as they are, and the session stays ended
        let words = "why 'so'?\n- $(date) \"quoted\"";
        assert!(talk(words).starts_with("HTTP/1.1 200"));
        let json = until(port, "\"answers\":true");
        assert!(json.contains("\"sessions\":[]"), "{json}");
        // one at a time, and no terminal opens it meanwhile
        assert!(talk("more").contains("answers you now"));
        let no = call(port, "POST", "/resume", CLAUDE);
        assert!(no.starts_with("HTTP/1.1 409"), "{no}");
        // a draft of the agent is attached; the answer to one of another conversation is empty
        let file = home.join("dev/a/.tf/tf.md");
        let text = std::fs::read_to_string(&file).unwrap();
        std::fs::write(&file, format!("{text}\n## [draft] a new one\n`99`\n")).unwrap();
        let other =
            format!("Tf-Root: {root}\r\nTf-Claude: d746a8bc-01a1-4548-94b5-e74de1e25e01\r\n");
        assert!(call_as(port, "POST", "/session/attach", "99", &other).ends_with("\r\n\r\n"));
        assert!(call_as(port, "POST", "/session/attach", "99 98", &who).ends_with("\r\n\r\n1"));
        let json = until(port, "{\"id\":99,\"status\":\"pending\"}");
        assert!(whole(&json, 99).contains("\"attached\":1,"), "{json}");
        assert!(json.contains("\"sessions\":[]"), "{json}");
        std::fs::write(home.join("dev/go"), "0").unwrap();
        for _ in 0..1500 {
            if !get(port, "/graph").contains("\"answers\"") {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        // an answer that fails says why
        assert!(talk("again").starts_with("HTTP/1.1 200"));
        std::fs::write(home.join("dev/go"), "3").unwrap();
        let json = until(port, "\"unanswered\":\"");
        assert!(json.contains("exit status: 3: it broke"), "{json}");
        let talked = std::fs::read_to_string(home.join("dev/talked")).unwrap();
        assert!(talked.contains(&format!("| {words}\n")), "{talked}");
        assert!(
            talked.contains(&format!("--permission-mode auto --resume {CLAUDE} ")),
            "{talked}"
        );
        // the draft is planned in the same session and conversation
        let said = call(port, "POST", "/play?on", "99");
        assert!(said.contains("started claude"), "{said}");
        let json = until(port, "\"state\":\"planning\"");
        assert!(json.contains("\"sessions\":[{\"id\":1,"), "{json}");
        assert!(!json.contains("\"unanswered\""), "{json}");
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn a_task_of_a_talk_takes_a_finalized_session_out_of_the_history() {
        let mut st = State::new(vec![src(P, DOC)], None, no_start());
        st.begin(&[2], None, None, Some(CLAUDE)).unwrap();
        for (i, stage) in Stage::ALL.into_iter().enumerate().skip(1) {
            let r = progress::enter(&mut st.sessions[0].stays, stage, ALL, i as u64);
            (r.end, r.done) = (Some(i as u64 + 1), true);
            let r = progress::enter(&mut st.sessions[0].stays, stage, 2, i as u64);
            (r.end, r.done) = (Some(i as u64 + 1), true);
        }
        st.end(1).unwrap();
        assert_eq!(st.block(&st.sessions[0]), Block::History);
        // while it answers it may change the repository as an implementation does
        st.sessions[0].talk = Talk::Answers;
        let of = |st: &State, id: u64| st.sessions.iter().find(|s| s.id == id).unwrap().clone();
        st.begin(&[5], None, None, None).unwrap();
        let why = st.held(&of(&st, 2)).unwrap();
        assert!(
            why.contains("the session 1, whose agent answers you now"),
            "{why}"
        );
        assert!(st.held(&of(&st, 1)).unwrap().contains("has answered you"));
        assert!(st.busy().len() == 1);
        let s = st.sessions.iter_mut().find(|s| s.id == 1).unwrap();
        s.talk = Talk::No;
        assert_eq!(st.held(&of(&st, 2)), None);
        st.end(2).unwrap();
        // the owner let its open task go, and it does not come back with the new one
        st.free(1);
        let new = "## [todo] another\n`77`\n";
        st.sources = vec![src(P, &format!("{DOC}\n{new}"))];
        st.sessions.retain(|s| s.id == 1);
        assert_eq!(st.attach(CLAUDE, &[77]), Some(1));
        let s = of(&st, 1);
        assert!(!s.free && s.has(77) && !s.has(2));
        assert_ne!(st.block(&s), Block::History);
        assert_eq!(st.next_of(&st.sessions[0]), Some("plan"));
        // a task it has already is not attached twice
        assert_eq!(st.attach(CLAUDE, &[77]), None);
    }

    /// A saved plan of the task `id` in the home folder `root`.
    fn a_plan(root: &Path, doc: &str, id: u64) -> Session {
        let doc = Document::parse(doc);
        let mark = doc.tasks[doc.find(id).unwrap()].mark();
        let mut s = Session {
            id,
            root: root.to_path_buf(),
            tasks: vec![(id, Status::Pending)],
            at: id,
            ended: Some(id),
            saved: Some(Saved {
                text: format!("do {id}\n\n## End\n\nQueue: yes\n"),
                marks: vec![(id, mark)],
            }),
            ..Session::default()
        };
        for task in [ALL, id] {
            let r = progress::enter(&mut s.stays, Stage::Plan, task, 1);
            (r.end, r.done) = (Some(2), true);
        }
        s
    }

    #[test]
    fn a_queue_starts_its_plans_one_after_the_other_and_waits_for_a_failed_one() {
        let script = "echo \"$2\" >> ../said; while [ ! -f ../go ]; do sleep 0.02; done; c=$(cat ../go); rm ../go; exit $c";
        let (home, starter) = files("queue", script);
        let root = home.join("dev/a");
        let file = root.join(".tf/tf.md");
        let doc = "## [todo] one\n`1`\n\n## [todo] two\n`2`\n\n## [todo] three\n`3`\n\n## [todo] four\n`4`\n";
        std::fs::write(&file, doc).unwrap();
        let plans: Vec<Session> = (1..=4).map(|id| a_plan(&root, doc, id)).collect();
        let mut store = Store::open(&store::file(&home)).unwrap();
        store.save_sessions(&plans, &[]).unwrap();
        drop(store);
        let port = disk_server(&home, no_start());
        until_times(port, "\"saved\":{\"changed\":[]}", 4);
        let ask =
            |port: u16, id: u64, what: &str| call(port, "POST", &format!("/plan/{id}/{what}"), "");
        let said = || std::fs::read_to_string(home.join("dev/said")).unwrap_or_default();
        // only a saved plan is queued
        assert!(ask(port, 9, "enqueue").starts_with("HTTP/1.1 409"));
        assert!(ask(port, 1, "dequeue").starts_with("HTTP/1.1 409"));
        // an implementation of a terminal runs: the first one waits for it, the others for their turn
        let who = format!("Tf-Root: {}\r\nTf-Claude: {CLAUDE}\r\n", root.display());
        call_as(port, "POST", "/session", "1", &who);
        call_as(port, "POST", "/session/5/update", "1 working", &who);
        for id in [2, 3, 4] {
            assert!(ask(port, id, "enqueue").starts_with("HTTP/1.1 200"));
        }
        // the owner drags the second one over the first; the next server has that order too
        let drag = |body: &str| call(port, "POST", "/plan/3/move", body);
        assert!(drag("2").starts_with("HTTP/1.1 400"));
        assert!(drag("before 1").contains("the session 1 is no longer in the queue"));
        assert!(drag("before 2").starts_with("HTTP/1.1 200"));
        let json = until(
            port,
            "\"waits\":\"waits for the session 5, which is implementing",
        );
        for (id, at) in [(3, 1), (2, 2), (4, 3)] {
            let s = whole_session(&json, id);
            assert!(
                s.contains(&format!("\"queued\":{{\"at\":{at},")) && s.contains("\"of\":3"),
                "{s}"
            );
        }
        // they are listed in their order
        let at = |id: u64| json.find(&format!("{{\"id\":{id},\"root\"")).unwrap();
        assert!(at(3) < at(2) && at(2) < at(4), "{json}");
        // the next server has the queue, and starts it once that session is over
        let port = disk_server(&home, starter);
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(said(), "");
        // a plan whose task was changed leaves the queue in its turn, with the reason
        std::fs::write(&file, doc.replace("three", "three and more")).unwrap();
        call_as(port, "DELETE", "/session/5", "", &who);
        let json = until(port, "\"state\":\"implementing\"");
        assert!(
            json.contains("\"refused\":\"it left the queue: the plan is outdated: "),
            "{json}"
        );
        let s = whole_session(&json, 3);
        assert!(!s.contains("\"queued\""), "{s}");
        // it fails: the queue waits for the owner, who ends that session
        std::fs::write(home.join("dev/go"), "3").unwrap();
        let json = until(
            port,
            "\"waits\":\"the queue waits for the failed session 6: ",
        );
        assert!(json.contains("\"at\":1,"), "{json}");
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(said(), "/tf -p 6\n");
        let failed = json.split("\"planned\":[").nth(1).unwrap();
        let failed = failed
            .split("{\"id\":")
            .find(|s| s.contains("\"left\":["))
            .unwrap();
        let failed: u64 = failed.split(',').next().unwrap().parse().unwrap();
        assert!(ask(port, failed, "enqueue").contains("its agent failed"));
        assert!(ask(port, failed, "discard").starts_with("HTTP/1.1 200"));
        until(port, "\"state\":\"implementing\"");
        for _ in 0..1500 {
            if said().lines().count() == 2 {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(said(), "/tf -p 6\n/tf -p 7\n");
        assert!(!get(port, "/graph?all=1").contains("\"queued\""));
        std::fs::write(home.join("dev/go"), "0").unwrap();
        until(port, "\"state\":\"done\"");
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn the_queue_of_a_project_holds_ten_and_leaves_them_in_order() {
        let tasks = 1..=12u64;
        let doc: String = tasks
            .clone()
            .map(|id| format!("## [todo] t{id}\n`{id}`\n\n"))
            .collect();
        let root = Path::new(P);
        let mut st = State::new(vec![src(P, &doc)], None, no_start());
        st.sessions = tasks.map(|id| a_plan(root, &doc, id)).collect();
        let model = models::DEFAULT;
        // a plan whose end does not merge gets no place, and the page says why
        let of = |st: &mut State, text: &str| {
            let s = st.sessions.iter_mut().find(|s| s.id == 12).unwrap();
            s.saved.as_mut().unwrap().text = text.into();
        };
        for (text, why) in [
            (
                "## End\n\nQueue: no, it only commits\n",
                "queued: it only commits",
            ),
            ("do it", "queued: the plan has no section"),
        ] {
            of(&mut st, text);
            let no = st.queue_up(12, model, false).unwrap_err();
            assert!(no.contains(why), "{no}");
            st.render();
            let s = whole_session(&st.all, 12);
            assert!(
                s.contains("\"unfit\":\"only a plan") && !s.contains("\"turn\""),
                "{s}"
            );
        }
        assert!(queue(root, &st.sessions).is_empty());
        // the page knows the place a plan would get: the one after the last
        st.render();
        assert!(whole_session(&st.all, 11).contains("\"turn\":1"));
        for id in 1..=3 {
            st.queue_up(id, model, false).unwrap();
        }
        st.render();
        assert!(whole_session(&st.all, 11).contains("\"turn\":4"));
        assert!(!whole_session(&st.all, 3).contains("\"turn\""));
        for id in 4..=10 {
            st.queue_up(id, model, false).unwrap();
        }
        assert_eq!(st.queue_up(11, model, false).unwrap_err(), FULL);
        // the page knows it before it asks; one that is in it keeps its place with another way
        st.render();
        assert!(whole_session(&st.all, 11).contains("\"full\":true"));
        assert!(!whole_session(&st.all, 11).contains("\"turn\""));
        assert!(!whole_session(&st.all, 3).contains("\"full\""));
        st.queue_up(3, model, true).unwrap();
        let line = |st: &State| {
            queue(root, &st.sessions)
                .iter()
                .map(|s| s.id)
                .collect::<Vec<_>>()
        };
        assert_eq!(line(&st), (1..=10).collect::<Vec<_>>());
        st.leave_queue(3).unwrap();
        st.queue_up(11, model, false).unwrap();
        st.free(1);
        st.drop_saved(2).unwrap();
        assert_eq!(line(&st), [4, 5, 6, 7, 8, 9, 10, 11]);
        // the first of each project is ready, and none while an update waits for its restart
        assert_eq!(st.ready(), [(4, false)]);
        st.update = Update::Installed(String::new());
        assert_eq!(st.ready(), []);
        st.update = Update::default();
        // one that goes on in its conversation waits until that may
        st.queue_up(4, model, true).unwrap();
        assert_eq!(st.ready(), []);
        let s = st.sessions.iter().find(|s| s.id == 4).unwrap();
        assert_eq!(
            s.queued.as_ref().unwrap().waits,
            "its Claude Code session is not known"
        );
    }

    #[test]
    fn a_queued_plan_is_moved_inside_the_queue_of_its_project() {
        let doc = |ids: std::ops::RangeInclusive<u64>| -> String {
            ids.map(|id| format!("## [todo] t{id}\n`{id}`\n\n"))
                .collect()
        };
        let other = "/home/me/dev/other";
        let (one, two) = (doc(1..=4), doc(5..=7));
        let (a, b) = (Path::new(P), Path::new(other));
        let mut st = State::new(vec![src(P, &one), src(other, &two)], None, no_start());
        let mine = (1..=4).map(|id| a_plan(a, &one, id));
        st.sessions = mine.chain((5..=7).map(|id| a_plan(b, &two, id))).collect();
        let model = models::DEFAULT;
        // the places of the two queues lie between each other; 4 and 7 come later
        for id in [1, 5, 2, 6, 3] {
            st.queue_up(id, model, false).unwrap();
        }
        let line = |st: &State, root: &Path| {
            let of = queue(root, &st.sessions);
            of.iter().map(|s| s.id).collect::<Vec<_>>()
        };
        let wait = st.sessions.iter_mut().find(|s| s.id == 1).unwrap();
        wait.queued.as_mut().unwrap().waits = "waits for something".into();
        for (id, by, after, is) in [
            (3, 1, false, [3, 1, 2]),
            (3, 2, true, [1, 2, 3]),
            (1, 2, true, [2, 1, 3]),
            (3, 1, false, [2, 3, 1]),
            // it is there already
            (3, 1, false, [2, 3, 1]),
            (3, 3, true, [2, 3, 1]),
        ] {
            st.move_queued(id, by, after).unwrap();
            assert_eq!(line(&st, a), is);
            assert_eq!(line(&st, b), [5, 6]);
        }
        // what the one that was first waited for is not said of it any more
        let waits = |s: &Session| s.queued.as_ref().is_some_and(|q| !q.waits.is_empty());
        assert!(!st.sessions.iter().any(waits));
        // a neighbour that has no place, is of another project or is not there changes nothing
        for (id, by) in [(2, 4), (4, 2), (2, 5), (2, 99)] {
            let before = st.sessions.clone();
            st.move_queued(id, by, false).unwrap_err();
            assert_eq!(st.sessions, before);
        }
        // a new one goes to the end, and the new first one starts
        st.queue_up(4, model, false).unwrap();
        st.queue_up(7, model, false).unwrap();
        assert_eq!(line(&st, a), [2, 3, 1, 4]);
        assert_eq!(line(&st, b), [5, 6, 7]);
        assert_eq!(st.ready(), [(2, false), (5, false)]);
    }

    #[test]
    fn a_session_leaves_the_repository_as_its_plan_promised() {
        let (home, starter) = files("promise", "exit 0");
        let root = home.join("dev/a");
        let doc = "## [todo] one\n`1`\n\n## [todo] two\n`2`\n";
        std::fs::write(root.join(".tf/tf.md"), doc).unwrap();
        let git = |args: &[&str]| {
            let mut git = Command::new("git");
            git.args(["-c", "user.name=a", "-c", "user.email=a@b"])
                .args(args);
            assert!(git.current_dir(&root).output().unwrap().status.success());
        };
        git(&["init", "-b", "main"]);
        git(&["add", "."]);
        git(&["commit", "-m", "a"]);
        assert_eq!(unready(&root, false), None);
        let mut other = a_plan(&root, doc, 2);
        other.saved.as_mut().unwrap().text = "## End\n\nQueue: no, it only commits\n".into();
        let mut store = Store::open(&store::file(&home)).unwrap();
        store
            .save_sessions(&[a_plan(&root, doc, 1), other], &[])
            .unwrap();
        drop(store);
        let port = disk_server(&home, starter);
        let who = format!("Tf-Root: {}\r\nTf-Claude: {CLAUDE}\r\n", root.display());
        let begin = |id: &str| {
            let said = call_as(port, "POST", "/session", id, &who);
            assert!(said.starts_with("HTTP/1.1 200"), "{said}");
        };
        let end = |body: &str| call_as(port, "DELETE", "/session/-", body, &who);
        begin("1");
        git(&["switch", "-c", "the-work"]);
        let no = end("");
        assert!(no.starts_with("HTTP/1.1 409"), "{no}");
        assert!(
            no.contains("the branch the-work instead of main, nothing uncommitted"),
            "{no}"
        );
        // a project that works on the branch that is checked out has only its files to look at
        assert_eq!(unready(&root, true), None);
        git(&["switch", "main"]);
        std::fs::write(root.join("b"), "b").unwrap();
        assert!(end("").contains("the branch main, 1 file not committed"));
        assert!(unready(&root, true).is_some());
        // the tasks are bookkeeping
        std::fs::remove_file(root.join("b")).unwrap();
        std::fs::write(root.join(".tf/tf.md"), format!("{doc}\nmore\n")).unwrap();
        std::fs::write(root.join(".tf/tags.md"), "x").unwrap();
        assert_eq!(unready(&root, false), None);
        std::fs::write(root.join("b"), "b").unwrap();
        assert!(end("left it was there").starts_with("HTTP/1.1 200"));
        // a plan that promised nothing is not looked at
        begin("2");
        assert!(end("").starts_with("HTTP/1.1 200"));
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn a_plan_that_waits_for_its_approval_is_queued_as_it_is_saved() {
        let (home, port) = disk("queue-plan", "echo \"$2\" >> ../said; sleep 5");
        let root = home.join("dev/a");
        let who = format!("Tf-Root: {}\r\nTf-Claude: {CLAUDE}\r\n", root.display());
        // another one implements in the same project
        let other = format!(
            "Tf-Root: {}\r\nTf-Claude: d746a8bc-01a1-4548-94b5-e74de1e25e01\r\n",
            root.display()
        );
        call_as(port, "POST", "/session", "3", &other);
        call_as(port, "POST", "/session/1/update", "3 working", &other);
        call_as(port, "POST", "/session", "7", &who);
        let page = page(port);
        let hook = {
            let who = who.clone();
            let exit = exit_to_queue();
            thread::spawn(move || plan_hook(port, "/hook", &exit, &who))
        };
        let json = until(port, "\"approve\":true");
        assert!(whole_session(&json, 2).contains("\"turn\":1"), "{json}");
        assert!(!whole_session(&json, 1).contains("\"turn\""), "{json}");
        assert!(call(port, "POST", "/plan/2/queue", "claude-haiku-5-5").starts_with("HTTP/1.1 200"));
        assert!(hook.join().unwrap().ends_with(r#"{"save":true}"#));
        crate::plan::save(port, &index::tf_md(&root), CLAUDE).unwrap();
        let json = until(port, "\"waits\":\"waits for the session 1, ");
        let s = whole_session(&json, 2);
        assert!(
            s.contains("\"model\":\"Haiku 5.5\"") && s.contains("\"on\":false"),
            "{s}"
        );
        call_as(port, "DELETE", "/session/1", "", &other);
        let json = until(port, "\"state\":\"implementing\"");
        assert!(json.contains("\"model\":\"Haiku 5.5\""), "{json}");
        drop(page);
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn the_owner_logs_in_and_out_of_claude_on_the_page() {
        // the login waits for the file `code`; `account` is who is logged in
        let script = r#"cd "$(dirname "$0")/../dev" || exit 1; echo "$*" >> auth
case "$2" in
status) cat account; grep -q true account ;;
login) echo "visit https://claude.example/oauth?x=1 now"; while [ ! -f code ]; do sleep 0.02; done; exit "$(cat code)" ;;
logout) echo '{"loggedIn": false}' > account ;;
esac"#;
        let (home, starter) = files("account", script);
        let is = |text: &str| std::fs::write(home.join("dev/account"), text).unwrap();
        let on = r#"{"loggedIn": true, "email": "a@b.c", "subscriptionType": "max"}"#;
        is(r#"{"loggedIn": false}"#);
        // a server of a test has no hand on the account of this machine
        let none = disk_server(&home, starter.clone());
        for what in ["login", "logout", "cancel"] {
            let no = call(none, "POST", &format!("/account/{what}"), "yes");
            assert!(no.starts_with("HTTP/1.1 409"), "{no}");
        }
        assert!(!home.join("dev/auth").exists());
        let starter = Start {
            account: true,
            ..starter
        };
        let port = disk_server(&home, starter);
        let click = |what: &str, body: &str| call(port, "POST", &format!("/account/{what}"), body);
        until(port, "\"account\":{\"state\":\"out\",\"email\":\"\",");
        // the page has the address while the login waits, and takes the login back
        assert!(click("cancel", "").starts_with("HTTP/1.1 409"));
        assert!(click("login", "").starts_with("HTTP/1.1 200"));
        until(port, "\"url\":\"https://claude.example/oauth?x=1\"");
        assert!(click("login", "").starts_with("HTTP/1.1 409"));
        assert!(click("cancel", "").starts_with("HTTP/1.1 200"));
        let json = until(port, "\"doing\":\"\"");
        assert!(json.contains("\"note\":\"\""), "{json}");
        // one that fails says so, and one that works shows the account
        std::fs::write(home.join("dev/code"), "4").unwrap();
        click("login", "");
        until(port, "\"note\":\"the login ended with exit status: 4\"");
        std::fs::write(home.join("dev/code"), "0").unwrap();
        is(on);
        click("login", "");
        until(
            port,
            "\"state\":\"in\",\"email\":\"a@b.c\",\"plan\":\"max\",\"doing\":\"\"",
        );
        // with a session that runs the logout wants a word more
        let who = format!(
            "Tf-Root: {}\r\nTf-Claude: {CLAUDE}\r\n",
            home.join("dev/a").display()
        );
        call_as(port, "POST", "/session", "7", &who);
        let no = click("logout", "");
        assert!(
            no.starts_with("HTTP/1.1 409") && no.ends_with("1 sessions run and may fail"),
            "{no}"
        );
        assert!(click("logout", "yes").starts_with("HTTP/1.1 200"));
        let json = until(port, "\"state\":\"out\"");
        assert!(json.contains("\"sessions\":[{\"id\":1,"), "{json}");
        let auth = std::fs::read_to_string(home.join("dev/auth")).unwrap();
        assert!(
            auth.contains("auth login --claudeai\n") && auth.contains("auth logout\n"),
            "{auth}"
        );
        // the account is not kept
        for file in [".tf/.tf.db", ".tf/.tf.db-wal"] {
            let kept = std::fs::read(home.join(file)).unwrap_or_default();
            assert!(!kept.windows(5).any(|w| w == b"a@b.c"), "{file}");
        }
        assert!(get(port, "/account/logout").starts_with("HTTP/1.1 404"));
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn a_play_with_a_fresh_agent_is_a_new_session_with_the_picked_tasks() {
        let (home, port) = disk("play-on", "sleep 5");
        let root = home.join("dev/a").display().to_string();
        let who = format!("Tf-Root: {root}\r\nTf-Claude: {CLAUDE}\r\n");
        call_as(port, "POST", "/session", "10 7", &who);
        call_as(port, "DELETE", "/session/1", "", &who);
        let json = until(port, "\"next\":\"plan\"");
        assert!(json.contains("\"ends\":true"), "{json}");
        let said = call(port, "POST", "/play", "7 3");
        // a fresh agent has a new session with what was picked, and the other task stays where it was
        assert!(
            said.contains("session 2\n") && !said.contains("session 1\n"),
            "{said}"
        );
        let json = until(port, "\"state\":\"planning\"");
        assert!(whole(&json, 7).contains("\"attached\":2,"), "{json}");
        assert!(whole(&json, 10).contains("\"attached\":1,"), "{json}");
        assert!(
            whole_session(&json, 1).contains("\"block\":\"stopped\""),
            "{json}"
        );
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn a_plan_is_saved_in_its_session_and_is_about_what_is_left() {
        let mut st = State::new(vec![src(P, DOC)], None, no_start());
        let shared = shared_of(State::new(Vec::new(), None, no_start()));
        st.begin(&[2, 5], None, None, Some(CLAUDE)).unwrap();
        st.update(1, "2 done").unwrap();
        st.plans_now(CLAUDE, Path::new(P));
        let body = "7\np1 7";
        assert_eq!(st.save_plan(&shared, 1, Some(Path::new(P)), body), Ok(1));
        let [s] = &st.sessions[..] else {
            panic!("{:?}", st.sessions);
        };
        assert_eq!((s.id, s.is_planned()), (1, true));
        let ids = |of: &[(u64, Status)]| of.iter().map(|t| t.0).collect::<Vec<_>>();
        assert_eq!(ids(&s.tasks), [2, 5, 7]);
        let marks = &s.saved.as_ref().unwrap().marks;
        assert_eq!(marks.iter().map(|m| m.0).collect::<Vec<_>>(), [5, 7]);
        // the owner drops it: the tasks stay with the session until they are let go
        assert_eq!(st.drop_saved(1), Ok(vec![2, 5, 7]));
        assert_eq!(st.next_of(&st.sessions[0]), Some("plan"));
        st.free(1);
        assert_eq!(st.next_of(&st.sessions[0]), None);
    }

    /// The looks of the stages of the session `session` and of the task `id`, a letter for each, the
    /// session a task names after its letter, and the states of the steps.
    fn way(st: &State, session: u64, id: u64) -> [String; 3] {
        let next = |s: &Session| Some((s.id, st.next_of(s)?));
        let nexts = st.sessions.iter().filter_map(next).collect();
        let [all, tasks] = st.progress_json(&nexts);
        let one = |v: &serde_json::Value| v[0].as_str().unwrap()[..1].to_string();
        let list = |v: &serde_json::Value| v.as_array().cloned().unwrap_or_default();
        let s = all.get(&session).cloned().unwrap_or_default();
        let steps = list(&s["steps"]);
        let steps = steps
            .iter()
            .map(|x| x["state"].as_str().unwrap()[..1].to_string());
        let t = tasks.get(&id).cloned().unwrap_or_default();
        let t = list(&t);
        let t = t.iter().map(|x| {
            let ids = list(&x[1])
                .iter()
                .map(|r| r[0].to_string())
                .collect::<Vec<_>>();
            let ids = if ids.is_empty() {
                "0".into()
            } else {
                ids.join("+")
            };
            format!("{}{ids}", one(x))
        });
        [
            list(&s["stages"]).iter().map(one).collect(),
            t.collect::<Vec<_>>().join(" "),
            steps.collect(),
        ]
    }

    #[test]
    fn the_stages_and_the_steps_of_a_session_follow_its_work() {
        let mut st = State::new(vec![src(P, DOC)], None, no_start());
        st.begin(&[2, 5], None, None, Some(CLAUDE)).unwrap();
        st.plans_now(CLAUDE, Path::new(P));
        st.track(10);
        assert_eq!(way(&st, 1, 5), ["sntt", "s0 n1 t0 t0", ""]);
        // the plan is approved with its steps: a task is implemented when it is worked
        let plan = "# P\n\n## Steps\n\n1. one (2)\n1. two (`p1`)\n3. three (5)\n";
        st.planner(CLAUDE).unwrap().text = plan.into();
        st.plan_committed(1, None, "7\np1 7");
        st.track(20);
        assert_eq!(way(&st, 1, 5), ["sdnt", "s0 d1 t0 t0", "ttt"]);
        assert_eq!(way(&st, 1, 7)[1], "s0 d1 t0 t0");
        assert_eq!(st.sessions[0].steps[1].tasks, [7]);
        assert!(st.step(1, "9").is_err() && st.step(1, "x").is_err());
        st.step(1, "1").unwrap();
        st.update(1, "2 working").unwrap();
        st.track(30);
        assert_eq!(way(&st, 1, 2), ["sdnt", "s0 d1 n1 t0", "ntt"]);
        // a task that is done ends its steps
        st.update(1, "2 done").unwrap();
        st.track(40);
        assert_eq!(way(&st, 1, 2)[2], "dtt");
        st.step(1, "3").unwrap();
        for id in ["5", "7"] {
            st.update(1, &format!("{id} done")).unwrap();
        }
        st.sessions[0].finalizing = true;
        st.track(50);
        assert_eq!(way(&st, 1, 5)[0], "sddn");
        assert_eq!(way(&st, 1, 5)[2], "ddd");
        st.sources = vec![src(P, &DOC.replace("[todo]", "[done]"))];
        st.end(1).unwrap();
        st.track(60);
        assert_eq!(way(&st, 1, 5)[0], "sddd");
        let row = progress::row(&st.sessions[0].stays, Stage::Finalize, ALL).unwrap();
        assert_eq!((row.at, row.end), (50, Some(60)));
    }

    #[test]
    fn a_task_that_is_closed_after_the_end_was_asked_is_implemented() {
        let mut st = State::new(vec![src(P, DOC)], None, no_start());
        st.begin(&[2, 5], None, None, Some(CLAUDE)).unwrap();
        st.plans_now(CLAUDE, Path::new(P));
        st.track(10);
        st.approved(CLAUDE);
        for id in [2, 5] {
            st.update(1, &format!("{id} working")).unwrap();
        }
        st.track(20);
        // the agent asks how the session ends: both tasks are open, and nobody implements
        progress::leave(&mut st.sessions[0].stays, &[], 30, |_, task| task == ALL);
        st.sessions[0].finalizing = true;
        st.track(40);
        let row = |st: &State, id| {
            let r = progress::row(&st.sessions[0].stays, Stage::Implement, id).unwrap();
            (r.done, r.end)
        };
        assert_eq!(row(&st, 2), (false, Some(30)));
        // the owner answered: one is reported, and the session stops before the other is closed
        st.update(1, "2 done").unwrap();
        st.track(50);
        assert_eq!(row(&st, 2), (true, Some(30)));
        st.end(1).unwrap();
        st.track(60);
        st.sources = vec![src(P, &DOC.replace("[todo]", "[done]"))];
        st.track(70);
        assert!(way(&st, 1, 2)[1].contains(" d1 d1"), "{:?}", way(&st, 1, 2));
        // somebody else finished that one
        assert_eq!(row(&st, 5), (false, Some(30)));
    }

    #[test]
    fn a_failed_agent_and_a_plan_with_no_steps_are_shown_as_they_are() {
        let mut st = State::new(vec![src(P, DOC)], None, no_start());
        st.runs.push(Run {
            n: 4,
            agent: "fake".into(),
            state: RunState::Planning,
            log: PathBuf::new(),
            note: String::new(),
            model: String::new(),
        });
        st.begin(&[2, 5], None, Some(4), Some(CLAUDE)).unwrap();
        // the agent is there before its Claude Code says a word
        st.track(10);
        assert_eq!(way(&st, 1, 2)[0], "sntt");
        st.plans_now(CLAUDE, Path::new(P));
        st.approved(CLAUDE);
        st.update(1, "2 working").unwrap();
        st.track(20);
        // the tasks are the steps
        assert_eq!(way(&st, 1, 2), ["sdnt", "s0 d1 n1 t0", "nt"]);
        st.runs[0].state = RunState::Failed;
        st.end(1).unwrap();
        st.track(30);
        assert_eq!(way(&st, 1, 2)[..2], ["swft", "s0 w1 f1 t0"]);
        // a session that kept no stage shows none
        st.sessions[0].stays.clear();
        st.track(40);
        assert_eq!(way(&st, 1, 2), ["", "", ""]);
    }

    const OTHER_AGENT: &str = "0f0f0f0f-0000-4000-8000-000000000001";

    /// A session that ended at `at` and was in `stage` with the task 2; `done` when it completed that.
    fn past(id: u64, at: u64, stage: Stage, done: bool) -> Session {
        let row = |task| Stay {
            stage,
            task,
            at: at - 1,
            end: Some(at),
            done,
            secs: 0,
        };
        Session {
            ended: Some(at),
            stays: vec![row(ALL), row(2)],
            ..session(id, P, &[(2, Status::Pending)])
        }
    }

    #[test]
    fn a_task_goes_through_a_session_for_each_stage_and_names_them_all() {
        let mut st = State::new(vec![src(P, DOC)], None, no_start());
        let shared = shared_of(State::new(Vec::new(), None, no_start()));
        st.sessions.push(past(2, 10, Stage::Groom, true));
        assert_eq!(st.block(&st.sessions[0]), Block::Groomed);
        assert_eq!(st.next_of(&st.sessions[0]), Some("plan"));
        // another agent plans it, and its plan is saved
        let plan = st.begin(&[2], None, None, Some(CLAUDE)).unwrap();
        assert_eq!(plan, 3, "one more than the highest");
        assert_eq!(st.next_of(&st.sessions[0]), None);
        st.plans_now(CLAUDE, Path::new(P));
        st.track(20);
        assert_eq!(
            st.save_plan(&shared, plan, Some(Path::new(P)), ""),
            Ok(plan)
        );
        assert_eq!(st.block(&st.sessions[1]), Block::Planned);
        assert_eq!(st.next_of(&st.sessions[1]), Some("start"));
        // it is groomed again: the plan went on without its session, and cannot start
        let at = now() + 5;
        st.sessions.push(past(90, at, Stage::Groom, true));
        assert_eq!(st.outdated(&st.sessions[1]), [2]);
        assert_eq!(st.block(&st.sessions[1]), Block::History);
        assert_eq!(st.next_of(&st.sessions[1]), None);
        assert_eq!(way(&st, 2, 2)[1], format!("d90+2 w{plan} t0 t0"));
        // and implemented by one more
        let last = st.begin(&[2], None, None, Some(OTHER_AGENT)).unwrap();
        assert!(st.sessions[3].saved.is_none());
        st.update(last, "2 working").unwrap();
        st.track(at + 10);
        let want = format!("d90+2 d{plan} n{last} t0");
        assert_eq!(way(&st, 2, 2)[1], want);
        let ended = st.sessions.iter().filter(|s| s.ended.is_some());
        assert!(ended.clone().all(|s| st.block(s) == Block::History));
        assert_eq!(ended.count(), 3);
    }

    #[test]
    fn what_an_older_agent_says_of_a_task_that_went_on_changes_nothing() {
        let mut st = State::new(vec![src(P, DOC)], None, no_start());
        st.begin(&[2], None, None, Some(CLAUDE)).unwrap();
        st.end(1).unwrap();
        let new = st.begin(&[2], None, None, Some(OTHER_AGENT)).unwrap();
        let late = st.meant(2, Some(CLAUDE));
        assert!(
            matches!(&late, Err(No::Refused(why)) if why.contains("another agent")),
            "{late:?}"
        );
        // its own agent, and the owner in a plain terminal
        assert_eq!(st.meant(2, Some(OTHER_AGENT)), Ok(new));
        assert_eq!(st.meant(2, None), Ok(new));
    }

    #[test]
    fn a_session_whose_agent_is_gone_is_taken_over_and_one_that_works_is_not() {
        let mut st = State::new(vec![src(P, DOC)], None, no_start());
        st.runs.push(Run {
            n: 4,
            agent: "fake".into(),
            state: RunState::Planning,
            log: PathBuf::new(),
            note: String::new(),
            model: String::new(),
        });
        st.begin(&[2], None, Some(4), Some(CLAUDE)).unwrap();
        let no = st.begin(&[2], None, None, Some(OTHER_AGENT));
        assert!(matches!(no, Err(No::Refused(_))), "{no:?}");
        assert_eq!(st.sessions.len(), 1);
        st.runs[0].state = RunState::Stopped;
        let new = st.begin(&[2], None, None, Some(OTHER_AGENT)).unwrap();
        assert!(st.sessions[0].ended.is_some());
        assert_eq!(attached(2, &st.sessions).unwrap().id, new);
        let runs = st.sessions.iter().filter(|s| s.ended.is_none());
        assert_eq!(runs.count(), 1);
    }

    #[test]
    fn a_planning_that_breaks_off_leaves_the_saved_plan_and_an_implementation_takes_it() {
        let mut st = State::new(vec![src(P, DOC)], None, no_start());
        let shared = shared_of(State::new(Vec::new(), None, no_start()));
        st.begin(&[2], None, None, Some(CLAUDE)).unwrap();
        st.plans_now(CLAUDE, Path::new(P));
        st.save_plan(&shared, 1, Some(Path::new(P)), "").unwrap();
        let of = |st: &State| (st.outdated(&st.sessions[0]), st.next_of(&st.sessions[0]));
        assert_eq!(of(&st), (vec![], Some("start")));
        let id = st.begin(&[2], None, None, Some(OTHER_AGENT)).unwrap();
        st.plans_now(OTHER_AGENT, Path::new(P));
        st.track(now());
        assert_eq!(of(&st), (vec![2], None));
        st.end(id).unwrap();
        st.track(now());
        assert_eq!(of(&st), (vec![], Some("start")));
        // one that began to work the task has it, also when it ends half way
        st.sessions
            .push(past(90, now() + 5, Stage::Implement, false));
        assert_eq!(of(&st), (vec![2], None));
    }

    #[test]
    fn a_session_that_ended_stands_in_the_block_of_its_last_stage() {
        let doc = Document::parse(DOC);
        let closed = Document::parse(&DOC.replace("[todo]", "[done]"));
        let of = |s: &Session, doc: &Document| {
            let task = |id| doc.tasks.iter().find(|t| t.id == Some(id));
            block_of(s, std::slice::from_ref(s), task)
        };
        for (stage, want) in [
            (Stage::Groom, Block::Groomed),
            (Stage::Plan, Block::Planned),
            (Stage::Implement, Block::Implemented),
            (Stage::Finalize, Block::History),
        ] {
            let s = past(2, 10, stage, true);
            assert_eq!(of(&s, &doc), want);
            // the owner ended it
            let s = Session { free: true, ..s };
            assert_eq!(of(&s, &doc), Block::History);
        }
        // closed and not finalized: the work is done, and how it ends was not said
        let s = past(2, 10, Stage::Implement, true);
        assert_eq!(of(&s, &closed), Block::Implemented);
        assert_eq!(of(&past(2, 10, Stage::Plan, true), &closed), Block::History);
        assert_eq!(of(&past(2, 10, Stage::Plan, false), &doc), Block::Stopped);
        // one of a version that kept no stages
        let bare = Session {
            stays: Vec::new(),
            ..past(2, 10, Stage::Plan, true)
        };
        assert_eq!(of(&bare, &doc), Block::Stopped);
        assert_eq!(of(&bare, &closed), Block::History);
    }

    #[test]
    fn two_plays_of_one_task_at_once_start_one_agent() {
        let (home, port) = disk("two-plays", "echo x >> ../said; sleep 5");
        let play = || thread::spawn(move || call(port, "POST", "/play", "7"));
        let all = [play(), play(), play()].map(|t| t.join().unwrap());
        let ok = all.iter().filter(|r| r.starts_with("HTTP/1.1 200"));
        assert_eq!(ok.count(), 1, "{all:?}");
        let no = all.iter().filter(|r| r.starts_with("HTTP/1.1 409"));
        assert_eq!(no.count(), 2, "{all:?}");
        let json = until(port, "\"state\":\"planning\"");
        assert_eq!(json.matches("\"agent\":{").count(), 1, "{json}");
        std::fs::remove_dir_all(home).unwrap();
    }

    /// Why `mine` must not be implemented beside a running implementation of `theirs`, in the files
    /// `sources`.
    fn beside(mine: &[u64], theirs: &[u64], sources: &[Source]) -> Option<String> {
        let of = |ids: &[u64], st: Status| ids.iter().map(|id| (*id, st)).collect::<Vec<_>>();
        let s = session(mine[0], P, &of(mine, Status::Pending));
        let x = session(theirs[0], P, &of(theirs, Status::Working));
        let tasks = sources.iter().flat_map(|s| s.doc.tasks.iter().cloned());
        let joined = Document {
            tasks: tasks.collect(),
            ..Document::default()
        };
        let all = [s.clone(), x];
        let home = Some(Path::new(HOME));
        held(&s, sources, &Graph::new(&joined), home, (&all, &[], &[]))
    }

    #[test]
    fn implementations_run_side_by_side_only_when_they_cannot_meet() {
        // every project is a repository of its own; `up` is open behind 1 and 2, `old` is closed
        // behind 3 and 4, and 5 is in the repository of 1 by its chip
        let sources = [
            src(
                HOME,
                "## [todo] five\n`5`\\\n`/dev/a`\n\n## [todo] up\n`9`\n\n## [done] old\n`8`\n",
            ),
            src("/h/dev/a", "## [todo] one\n`1`\\\n`<9`\n"),
            src(
                "/h/dev/b",
                "## [todo] two\n`2`\\\n`<9`\n\n## [todo] four\n`4`\\\n`<8`\n",
            ),
            src(
                "/h/dev/c",
                "## [todo] three\n`3`\\\n`<8`\n\n## [todo] six\n`6`\\\n`<2`\n",
            ),
        ];
        let why = |mine: &[u64], theirs: &[u64]| beside(mine, theirs, &sources);
        // apart: other repositories, and a closed task behind both holds no work
        assert_eq!(why(&[3], &[4]), None);
        assert_eq!(why(&[3], &[1]), None);
        // a task both wait for
        assert!(why(&[1], &[2]).unwrap().contains("both need the task 9"));
        // one is inside the cone of the other, whichever starts first
        assert!(why(&[6], &[2]).unwrap().contains("the task 2"));
        assert!(why(&[2], &[6]).unwrap().contains("the task 2"));
        // one repository, by the home folder or by the chip
        assert!(why(&[4], &[2]).unwrap().contains("both work in dev/b"));
        assert!(why(&[5], &[1]).unwrap().contains("both work in dev/a"));
        // the reason names the session to look at
        assert!(why(&[4], &[2]).unwrap().contains("session 2"));
    }

    #[test]
    fn a_session_implements_when_its_hooks_its_run_or_its_tasks_say_so() {
        let mut s = session(2, P, &[(2, Status::Pending)]);
        assert!(!implements(&s, &[], &[]));
        s.tasks[0].1 = Status::Working;
        assert!(implements(&s, &[], &[]));
        s.claude = Some(CLAUDE.into());
        let mut p = Planner {
            claude: CLAUDE.into(),
            mode: Mode::Planning,
            text: String::new(),
            waits: Vec::new(),
            changed: Vec::new(),
        };
        // the hooks know better: it plans again
        assert!(!implements(&s, &[], std::slice::from_ref(&p)));
        p.mode = Mode::Implementing;
        assert!(implements(&s, &[], std::slice::from_ref(&p)));
        s.ended = Some(9);
        assert!(!implements(&s, &[], &[p]));
    }

    #[test]
    fn a_plan_is_not_started_beside_an_implementation_it_meets() {
        let (home, port) = disk("held", "sleep 5");
        save_a_plan(&home, port);
        let root = home.join("dev/a").display().to_string();
        // an agent works the task 3 in the same repository
        let who = format!("Tf-Root: {root}\r\n");
        call_as(port, "POST", "/session", "3", &who);
        assert!(!get(port, "/graph").contains("\"held\""));
        call(port, "POST", "/session/2/update", "3 working");
        until(port, "\"held\":\"waits for the session 2,");
        let no = call(port, "POST", "/plan/1/implement", "");
        assert!(
            no.starts_with("HTTP/1.1 409") && no.contains("both work in dev/a"),
            "{no}"
        );
        // plans go on beside it: a play starts an agent of its own
        call(port, "POST", "/plan/1/discard", "");
        let said = call(port, "POST", "/play", "7");
        assert!(said.ends_with("dev/a: started claude\n"), "{said}");
        // a plan that waits for its approval is held too, until the other one ends
        let me = format!("{who}Tf-Claude: {CLAUDE}\r\n");
        call_as(port, "POST", "/session", "10", &me);
        let page = page(port);
        let hook = thread::spawn(move || plan_hook(port, "/hook", EXIT, &me));
        until(port, "\"approve\":true");
        until(port, "\"held\":\"waits for the session 2,");
        assert!(call(port, "POST", "/plan/4/start", "").starts_with("HTTP/1.1 400"));
        call(port, "DELETE", "/session/2", "");
        assert!(!get(port, "/graph").contains("\"held\""));
        assert!(call(port, "POST", "/plan/4/start", "").starts_with("HTTP/1.1 200"));
        assert!(hook.join().unwrap().ends_with(r#"{"start":true}"#));
        drop(page);
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn a_saved_plan_is_planned_again_or_ends_when_its_tasks_are_worked_otherwise() {
        let (home, port) = disk("again", "sleep 5");
        save_a_plan(&home, port);
        // an agent in a terminal takes one of its tasks: the plan cannot start any more
        let root = home.join("dev/a").display().to_string();
        call_as(
            port,
            "POST",
            "/session",
            "7",
            &format!("Tf-Root: {root}\r\n"),
        );
        assert!(get(port, "/graph").contains("\"saved\":{\"changed\":[7]}"));
        let no = call(port, "POST", "/plan/1/implement", "");
        assert!(no.starts_with("HTTP/1.1 409") && no.ends_with(" 7"), "{no}");
        // it stopped with nothing done: the plan has its task back
        call(port, "DELETE", "/session/2", "");
        assert!(get(port, "/graph").contains("\"saved\":{\"changed\":[]}"));
        let said = call(port, "POST", "/plan/1/again", "");
        assert!(said.ends_with("started claude\n"), "{said}");
        let json = until(port, "\"state\":\"planning\"");
        assert!(json.contains("\"planned\":[]"), "{json}");
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn an_agent_that_fails_is_in_the_history_with_its_log_and_holds_no_play() {
        let (home, port) = desk("fail", "echo no; exit 3");
        assert!(call(port, "POST", "/play", "10").ends_with("dev/a: started claude\n"));
        let json = until(port, "\"state\":\"failed\"");
        assert!(
            json.contains("\"sessions\":[],\"history\":[{\"id\":1,"),
            "{json}"
        );
        assert!(
            json.contains("\"note\":\"the agent ended with exit status: 3\""),
            "{json}"
        );
        // nothing holds the project: the next play starts an agent again
        assert!(call(port, "POST", "/play", "10").ends_with("dev/a: started claude\n"));
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn claude_is_started_with_the_path_of_the_shell_of_the_owner() {
        // a "shell" whose startup files add a folder: claude is there, and nowhere on the `PATH`
        // of this process
        let home = crate::index::tests::tmp("ui-shell-path");
        std::fs::create_dir_all(home.join("dev/a")).unwrap();
        let bin = fake_claude(&home, "echo planned $2");
        let start = |path: Option<String>| {
            let logs = home.join(".tf").join(".agents");
            let sources = vec![src(
                &home.join("dev/a").to_string_lossy(),
                "## [todo] a\n`10`\n",
            )];
            let starter = match path {
                Some(path) => Start {
                    path: Some(path),
                    path_of: "`/bin/zsh -l -i`".into(),
                    ..Start::inherit(logs)
                },
                None => Start::inherit(logs),
            };
            server_of(sources, &home, starter)
        };
        // with the `PATH` of the server it is not found (a folder with no claude first: the path
        // of the server may have one of its own, so the test names an empty one)
        let empty = home.join("empty");
        std::fs::create_dir_all(&empty).unwrap();
        let port = start(Some(format!("{}:/usr/bin:/bin", empty.display())));
        call(port, "POST", "/play", "10");
        until(
            port,
            "`claude` is not on the PATH of `/bin/zsh -l -i`: install it",
        );
        // with the one the shell gave it is
        let path = format!("{}:/usr/bin:/bin", bin.display());
        let port = start(Some(path));
        call(port, "POST", "/play", "10");
        until(port, "\"state\":\"stopped\"");
        let logs: Vec<String> = std::fs::read_dir(home.join(".tf").join(".agents"))
            .unwrap()
            .map(|f| std::fs::read_to_string(f.unwrap().path()).unwrap())
            .collect();
        assert!(
            logs.iter().any(|l| l.ends_with("planned /tf -t 10\n")),
            "{logs:?}"
        );
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn the_session_of_a_started_agent_replaces_the_one_the_server_made_for_it() {
        let none = no_start();
        let mut st = State::new(world(), Some(PathBuf::from(HOME)), none);
        let a = Path::new("/h/dev/a");
        st.runs.push(Run {
            n: 5,
            agent: "claude".into(),
            state: RunState::Planning,
            log: PathBuf::from("/h/.tf/.agents/5.log"),
            note: String::new(),
            model: String::new(),
        });
        assert_eq!(st.start(&[10], Some(a), Some(5)), Ok(1));
        // the agent hands over its plan with a task that it wrote: one session, still of that agent
        st.plan_committed(1, None, "7");
        assert_eq!(st.start(&[7, 10], Some(a), Some(5)), Ok(1));
        let running = |st: &State| -> Vec<(u64, Option<u64>)> {
            let on = st.sessions.iter().filter(|s| s.ended.is_none());
            on.map(|s| (s.id, s.run)).collect()
        };
        assert_eq!(running(&st), [(1, Some(5))]);
        // a session that does not say its number is known by its tasks only: it keeps its agent
        assert_eq!(st.start(&[7], Some(a), None), Ok(1));
        assert_eq!(running(&st), [(1, Some(5))]);
        // while the process runs its words are the ones of the planning agent
        assert!(!st.heard(5));
        assert_eq!(st.runs[0].state, RunState::Planning);
        // it stopped and the owner resumes it in a terminal: `tf resume` gave the number, so
        // the first word of that session says the agent is resumed, and the session it starts
        // is the one that was there, whatever task it names first: one session, not two
        st.runs[0].state = RunState::Stopped;
        assert!(st.heard(5) && !st.heard(5));
        assert_eq!(st.runs[0].state, RunState::Resumed);
        assert_eq!(st.start(&[10, 7], Some(a), Some(5)), Ok(1));
        assert_eq!(running(&st), [(1, Some(5))]);
        assert_eq!(st.start(&[7, 10], Some(a), Some(5)), Ok(1));
        assert_eq!(running(&st), [(1, Some(5))]);
        // a number the server never gave is no agent
        assert_eq!(
            st.start(&[20], Some(Path::new("/h/dev/b")), Some(99)),
            Ok(2)
        );
        assert_eq!(running(&st), [(1, Some(5)), (2, None)]);
        // the agent goes when the last session that shows it leaves the history
        st.end(1).unwrap();
        assert_eq!(st.runs.len(), 1);
        st.sessions.retain(|s| s.id != 1);
        st.end(2).unwrap();
        assert!(st.runs.is_empty());
    }

    #[test]
    fn only_this_server_and_its_own_page_are_answered() {
        let port = server(world());
        let a = "/h/dev/a";
        let own = format!("Tf-Root: {a}\r\nOrigin: http://127.0.0.1:{port}\r\n");
        assert!(call_as(port, "POST", "/session", "10", &own).starts_with("HTTP/1.1 200"));
        let local = format!("Tf-Root: {a}\r\nOrigin: http://localhost:{port}\r\n");
        assert!(call_as(port, "POST", "/pick", "10", &local).starts_with("HTTP/1.1 200"));
        // a page of another site: it may not change a thing, whatever it sends
        for origin in [
            "http://evil.example",
            "null",
            &format!("http://127.0.0.1:{}", port + 1),
        ] {
            let foreign = format!("Tf-Root: {a}\r\nOrigin: {origin}\r\n");
            for (method, path) in [
                ("POST", "/play"),
                ("POST", "/session"),
                ("DELETE", "/session/1"),
            ] {
                let r = call_as(port, method, path, "10", &foreign);
                assert!(
                    r.starts_with("HTTP/1.1 403"),
                    "{origin} {method} {path}: {r}"
                );
            }
        }
        assert!(get(port, "/graph").contains("\"sessions\":[{\"id\":1,"));
        // a name that resolves to this machine is not this server
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(
            s,
            "GET /graph HTTP/1.1\r\nHost: evil.example:{port}\r\n\r\n"
        )
        .unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).unwrap();
        assert!(out.starts_with("HTTP/1.1 403"), "{out}");
        assert!(own_host("localhost:7", 7) && !own_host("127.0.0.1", 7) && !own_host("", 7));
    }

    #[test]
    fn a_refused_request_gets_its_answer_and_no_reset() {
        let port = server(world());
        // more than the buffers of a socket hold, so that a body nobody reads is left in it
        let body = "x".repeat(2 * 1024 * 1024);
        let evil = "Origin: http://evil.example\r\n";
        for _ in 0..5 {
            let r = call_as(port, "POST", "/play", &body, evil);
            assert!(r.starts_with("HTTP/1.1 403"), "{r}");
            let r = call(port, "POST", "/nothing", &body);
            assert!(r.starts_with("HTTP/1.1 405"), "{r}");
        }
    }

    #[test]
    fn a_ping_says_it_is_a_tf_ui_and_counts_the_pages() {
        let port = server(vec![src(P, DOC)]);
        let p = ping(port).unwrap();
        assert_eq!(
            (p.version.as_str(), p.pid, p.pages, p.opened),
            (version::text().as_str(), std::process::id(), 0, None)
        );
        let mut ev = TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(ev, "GET /events HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n").unwrap();
        let mut line = String::new();
        let mut r = BufReader::new(ev.try_clone().unwrap());
        while !line.starts_with("event: graph") {
            line.clear();
            assert!(r.read_line(&mut line).unwrap() > 0);
        }
        assert_eq!(ping(port).unwrap().pages, 1);
        assert!(call(port, "POST", "/opened", "").starts_with("HTTP/1.1 200"));
        assert!(ping(port).unwrap().opened.is_some_and(|secs| secs < 5));
        // nothing answers on a free port, and something else than a tf ui is no tf ui
        let free = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = free.local_addr().unwrap().port();
        drop(free);
        assert_eq!(ping(port), None);
    }

    #[test]
    fn the_record_names_the_server_only_while_that_process_answers() {
        let home = std::env::temp_dir().join(format!("tf-ui-record-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join(".tf")).unwrap();
        assert_eq!(running(&home), None);
        assert_eq!(recorded_port(&home), None);
        let port = server(vec![src(P, DOC)]);
        let write =
            |pid: u32| std::fs::write(record(&home), format!("port={port}\npid={pid}\n")).unwrap();
        write(std::process::id());
        assert_eq!(recorded_port(&home), Some(port));
        assert_eq!(running(&home).map(|(p, _)| p), Some(port));
        // the port is answered by another process than the recorded one: the record is stale
        write(std::process::id() + 1);
        assert_eq!(running(&home), None);
        assert_eq!(field("port=7\npid=9\n", "pid"), Some("9"));
        assert_eq!(field("port=7\n", "pid"), None);
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn the_history_is_newest_first_and_capped() {
        let none = no_start();
        let mut st = State::new(vec![src(P, DOC)], Some(PathBuf::from(HOME)), none);
        for i in 0..(HISTORY as u64 + 3) {
            let mut s = session(100 + i, P, &[(2, Status::Done)]);
            s.ended = Some(10 + i);
            st.sessions.push(s);
        }
        // one more ending trims the oldest
        st.sessions.push(session(2, P, &[(2, Status::Working)]));
        st.end(2).unwrap();
        let ended: Vec<u64> = st
            .sessions
            .iter()
            .filter(|s| s.ended.is_some())
            .map(|s| s.id)
            .collect();
        assert_eq!(ended.len(), HISTORY);
        assert!(!ended.contains(&100), "the oldest went out");
        let json = graph(&st.sources, &st.sessions, true);
        let h = json.split("\"history\":").nth(1).unwrap();
        assert!(h.starts_with("[{\"id\":2,"), "newest first: {h}");
    }

    #[test]
    fn args() {
        let a = |v: &[&str]| parse_args(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(a(&[]), Ok(Opts::default()));
        let o = a(&["--port", "0", "--no-open"]).unwrap();
        assert_eq!((o.port, o.no_open, o.serve), (Some(0), true, false));
        assert!(a(&["--serve", "--port=1"]).unwrap().serve);
        assert!(
            a(&["--port", "x"]).is_err() && a(&["--ref", "main"]).is_err() && a(&["go"]).is_err()
        );
        assert!(a(&["stop"]).is_err());
        assert!(a(&["--web"]).unwrap().web && a(&["--quiet"]).unwrap().quiet);
        assert!(a(&["--web", "--quiet"]).is_err() && a(&["restart", "--web"]).is_err());
        let o = a(&["restart", "--port", "9", "--no-open"]).unwrap();
        assert_eq!((o.restart, o.port, o.no_open), (true, Some(9), true));
        assert!(a(&["restart"]).unwrap().restart && !a(&[]).unwrap().restart);
        assert!(a(&["restart", "--serve"]).is_err() && a(&["restart", "x"]).is_err());
        assert!(a(&["--no-open", "restart"]).is_err());
    }

    #[test]
    fn what_a_call_opens_follows_from_its_option_and_the_open_pages() {
        let on = |pages, windows, opened| Ping {
            version: "1".into(),
            pid: 1,
            pages,
            windows,
            opened,
        };
        let with = |args: &str| {
            let args: Vec<String> = args.split_whitespace().map(String::from).collect();
            parse_args(&args).unwrap()
        };
        let [none, page, window] = [on(0, 0, None), on(1, 0, None), on(2, 1, None)];
        for p in [&none, &page, &window] {
            assert_eq!(opens(&with(""), p), Opens::Window);
            assert_eq!(opens(&with("--no-open"), p), Opens::Nothing);
        }
        let quiet = with("--quiet");
        assert_eq!(opens(&quiet, &none), Opens::Window);
        assert_eq!(opens(&quiet, &page), Opens::Nothing);
        assert_eq!(opens(&quiet, &window), Opens::Nothing);
        // one that was opened a moment ago did not connect yet
        assert_eq!(opens(&quiet, &on(0, 0, Some(2))), Opens::Nothing);
        assert_eq!(opens(&quiet, &on(0, 0, Some(60))), Opens::Window);
        let web = with("--web");
        assert_eq!(opens(&web, &none), Opens::Browser(""));
        assert_eq!(opens(&web, &page), Opens::Browser(""));
        assert_eq!(opens(&web, &window), Opens::Browser("?view=native"));
    }

    #[test]
    fn the_view_of_the_window_is_kept_while_it_is_connected() {
        let port = server(vec![src(P, DOC)]);
        let status = |said: String| said[9..12].to_string();
        assert_eq!(status(get(port, "/view")), "404");
        assert_eq!(status(call(port, "POST", "/view", "{}")), "409");
        let mut ev = TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(
            ev,
            "GET /events?native=1 HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n"
        )
        .unwrap();
        let mut some = [0; 16];
        ev.read_exact(&mut some).unwrap();
        let p = ping(port).unwrap();
        assert_eq!((p.pages, p.windows), (1, 1));
        assert_eq!(
            status(call(port, "POST", "/view", "{\"tab\":\"tree\"}")),
            "200"
        );
        assert!(get(port, "/view").ends_with("{\"tab\":\"tree\"}"));
        // the window closes: the server sees it at the next beat of the stream
        drop(ev);
        let gone = (0..150).any(|_| {
            thread::sleep(Duration::from_millis(100));
            ping(port).unwrap().windows == 0
        });
        assert!(gone);
        assert_eq!(status(get(port, "/view")), "404");
    }

    #[test]
    fn a_restart_keeps_the_port_and_opens_no_second_page() {
        let old = |pages| Ping {
            version: "1".into(),
            pid: 1,
            pages,
            windows: 0,
            opened: None,
        };
        let new = |port, no_open, pages| {
            let opts = Opts {
                port,
                no_open,
                ..Opts::default()
            };
            let o = replacing(opts, 7000, &old(pages));
            (o.port, o.no_open)
        };
        assert_eq!(new(None, false, 1), (Some(7000), true));
        assert_eq!(new(Some(7000), false, 1), (Some(7000), true));
        assert_eq!(new(None, false, 0), (Some(7000), false));
        assert_eq!(new(None, true, 0), (Some(7000), true));
        // the page does not follow to another port
        assert_eq!(new(Some(8000), false, 1), (Some(8000), false));
    }

    #[test]
    fn serves_the_ui_and_the_graph_and_pushes_changes() {
        let text = Arc::new(Mutex::new(DOC.to_string()));
        let t = Arc::clone(&text);
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        serve(
            listener,
            move || Ok(vec![src(P, &t.lock().unwrap())]),
            Duration::from_millis(20),
            Some(PathBuf::from(HOME)),
            no_start(),
            None,
        )
        .unwrap();

        let page = get(port, "/");
        assert!(page.starts_with("HTTP/1.1 200 OK") && page.contains("<title>tf ui</title>"));
        assert!(get(port, "/tf_ui.js").contains("text/javascript"));
        assert!(get(port, "/tf_ui_bg.wasm").contains("application/wasm"));
        assert!(get(port, "/nope").starts_with("HTTP/1.1 404"));
        assert!(get(port, "/graph").ends_with(&one(DOC, &[], false)));
        assert!(get(port, "/graph?all=1").ends_with(&one(DOC, &[], true)));

        let mut ev = TcpStream::connect(("127.0.0.1", port)).unwrap();
        ev.set_read_timeout(Some(KEEP_ALIVE * 2)).unwrap();
        write!(ev, "GET /events HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n").unwrap();
        let mut r = BufReader::new(ev);
        let mut line = String::new();
        // a stream says at its start that there is a graph to load, and then that it lives
        for want in ["event: graph", "event: beat"] {
            while !line.starts_with(want) {
                line.clear();
                assert!(r.read_line(&mut line).unwrap() > 0);
            }
        }
        *text.lock().unwrap() = format!("{DOC}\n## [todo] third\n`9`\n");
        let mut got = String::new();
        while !got.starts_with("event: graph") {
            got.clear();
            r.read_line(&mut got).unwrap();
        }
        assert!(get(port, "/graph").contains("\"id\":9"));
    }

    #[test]
    fn the_reader_reads_every_registered_file_from_the_disk() {
        let home = std::env::temp_dir().join(format!("tf-ui-reader-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        let home = home.canonicalize().unwrap();
        let write = |root: &str, text: &str| {
            let d = home.join(root).join(".tf");
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("tf.md"), text).unwrap();
            home.join(root)
        };
        let repo = write("repo", "## [done] closed\n`1`\n");
        let plain = write("plain", "## [todo] plain\n`2`\n");
        index::write(&home, &[repo.clone(), plain.clone(), home.join("gone")]).unwrap();

        let mut reader = Reader::new(home.clone());
        let sources = reader.read();
        let roots: Vec<&Path> = sources.iter().map(|s| s.root.as_path()).collect();
        assert_eq!(
            roots,
            [plain.as_path(), repo.as_path()],
            "in the order of the index"
        );
        let json = graph_json(&sources, Some(&home), &Desk::default(), true);
        assert!(node(&json, 1).ends_with("\"root\":\"repo\",\"projects\":[\"repo\"],"));
        // a new `.tf` in the index and an edit show on the next read; the home joins when it has a file
        let later = write("later", "## [todo] later\n`3`\n");
        index::add(&home, &[later.clone()]).unwrap();
        write("", "## [todo] home\n`4`\n");
        write("plain", "## [todo] plain edited\n`2`\n");
        let sources = reader.read();
        let roots: Vec<&Path> = sources.iter().map(|s| s.root.as_path()).collect();
        assert_eq!(
            roots,
            [
                home.as_path(),
                later.as_path(),
                plain.as_path(),
                repo.as_path()
            ]
        );
        assert_eq!(sources[2].doc.tasks[0].title, "plain edited");
        std::fs::remove_dir_all(home).unwrap();
    }
}
