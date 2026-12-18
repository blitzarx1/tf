//! `tf live [--port <n>] [--ref <ref>] [--no-open]`: the live picture of the task graph, one for the
//! whole machine. A single server, bound to `127.0.0.1` only, serves the embedded ui
//! (`live_assets`), the graph of every registered `.tf` as JSON (`/graph`) and the changes of it as
//! server-sent events (`/events`), and it is where the agents meet the page: the sessions, the
//! picks and the plays. It never writes a `tf.md`.
//!
//! `tf live` is a client: it asks the server recorded in `$HOME/.tf/.live` (port and pid) and,
//! when none answers, starts one as a detached process (`tf live --serve`, output in
//! `$HOME/.tf/.live.log`) under a lock, so that two callers never start two. The server outlives
//! its caller; `tf live stop` stops it.
//!
//! The picture is the files on the disk (the index is read again on every poll, so a new `.tf`
//! shows up by itself), and an edit shows within a poll. A git ref (the tip of the default branch
//! of each repository, or `--ref` where it exists) is the base of the merge: a closed task is
//! `merged` when it is closed on the ref too, else `unmerged`, and an open task is `new` or
//! `changed` against it. A `.tf` outside git, or one that the ref does not have, has no markers.

use crate::index;
use crate::live_assets;
use crate::tfmd::graph::{Dir, Graph};
use crate::tfmd::{
    self,
    parser::{Document, Pic, Task},
};
use crate::version;
use std::collections::VecDeque;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::Duration;

pub const USAGE: &str = "usage: tf live [--port <n>] [--ref <ref>] [--no-open]
       tf live stop
  One live serves every registered .tf (`tf roots`) and every agent. `tf live` asks the server
  recorded in ~/.tf/.live; when none answers it starts one, detached (its output is in
  ~/.tf/.live.log), prints the url and returns. The browser is opened only when no page is
  connected to the server.
  stop      stop the server
  --port    the port on 127.0.0.1 of a server that is started (default 7878, else a free one)
  --ref     the git ref the merge is judged against, in the repositories that have it (default:
            the default branch of each repository)
  --no-open do not open the browser";
const DEFAULT_PORT: u16 = 7878;
const POLL: Duration = Duration::from_secs(1);
const KEEP_ALIVE: Duration = Duration::from_secs(15);
/// The base of the merge of a file is read again when the file changed, and every so many polls.
const BASE_EVERY: u64 = 5;
/// The name of the ref of a repository is resolved again every so many polls.
const REF_EVERY: u64 = 60;

#[derive(Debug, Default, PartialEq)]
struct Opts {
    port: Option<u16>,
    git_ref: Option<String>,
    no_open: bool,
    stop: bool,
    /// Be the server, in the foreground: what `tf live` starts detached.
    serve: bool,
}

fn parse_args(args: &[String]) -> Result<Opts, ()> {
    let mut o = Opts::default();
    if args.first().map(String::as_str) == Some("stop") {
        o.stop = true;
        return if args.len() == 1 { Ok(o) } else { Err(()) };
    }
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == "--no-open" {
            o.no_open = true;
        } else if a == "--serve" {
            o.serve = true;
        } else if a == "--port" {
            o.port = Some(it.next().ok_or(())?.parse().map_err(|_| ())?);
        } else if let Some(p) = a.strip_prefix("--port=") {
            o.port = Some(p.parse().map_err(|_| ())?);
        } else if a == "--ref" {
            o.git_ref = Some(it.next().ok_or(())?.clone());
        } else if let Some(r) = a.strip_prefix("--ref=") {
            o.git_ref = Some(r.to_string());
        } else {
            return Err(());
        }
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

/// One registered `.tf` as a poll read it: its home folder, the document on the disk and, in a
/// repository that has the file on the ref, the document of the ref.
#[derive(Clone)]
struct Source {
    root: PathBuf,
    doc: Document,
    base: Option<Document>,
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

/// The graph as the ui reads it (`live/src/model.rs`): the tasks of every source in one picture.
/// Tasks without an id or a pic are left out, and so are links to ids that no file has; of the
/// tasks that share an id the one of the first source is drawn. A link may join tasks of two
/// files. The tasks come grouped by tree (a connected component of the links), the biggest tree
/// first, trees of the same size in the order of their first task (the order of the sources, then
/// of the file), and in that order inside a tree; the ui lays the trees out in that order. The
/// edges are sorted, each from the blocking task to the blocked one. Without `all` only the trees
/// that hold an open task (⬜ ❔ 💤) or an unmerged one are given: the closed tasks nothing waits on
/// are history, not the picture of the work.
///
/// Each node has `root` (the home folder of its `.tf`, relative to `home`), `projects`
/// (`projects`), `merge` (`merged`, `unmerged`, `new`, `changed` or `open`, see `merge_of`,
/// against the base of its own source) and `blocked`: it has an open or an unmerged blocker.
/// Without a base every closed task is `merged` and every open one `open`. An unmerged blocker
/// does not block a task that a session works (a task of `sessions`): the agent plans it after the
/// blocker. The sessions go out as they are, with their tasks that the files have: the running ones
/// in `sessions`, the ended ones (`ended` is set) in `history`, the newest first. `listening` is
/// the home folders where an agent takes a play.
fn graph_json(
    sources: &[Source],
    home: Option<&Path>,
    sessions: &[Session],
    listening: &BTreeSet<PathBuf>,
    all: bool,
) -> String {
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
    let merged = Document {
        tasks: tasks.iter().map(|(_, _, t, _)| (*t).clone()).collect(),
        ..Document::default()
    };
    let g = Graph::new(&merged);
    let bases: Vec<Option<HashMap<u64, &Task>>> = sources
        .iter()
        .map(|s| {
            s.base
                .as_ref()
                .map(|b| b.tasks.iter().filter_map(|t| Some((t.id?, t))).collect())
        })
        .collect();
    let merge: HashMap<u64, &'static str> = tasks
        .iter()
        .map(|(id, pic, t, s)| {
            let in_base = bases[*s].as_ref().map(|b| b.get(id).copied());
            (*id, merge_of(*pic, t, in_base))
        })
        .collect();
    let in_session: HashSet<u64> = sessions
        .iter()
        .filter(|s| s.ended.is_none())
        .flat_map(|s| s.tasks.iter().map(|(t, _)| *t))
        .collect();
    let mut edges = BTreeSet::new();
    let mut root: Vec<usize> = (0..tasks.len()).collect();
    fn find(root: &mut [usize], mut i: usize) -> usize {
        while root[i] != i {
            root[i] = root[root[i]];
            i = root[i];
        }
        i
    }
    for (id, _, _, _) in &tasks {
        for &n in g.next(*id, Dir::Blocking) {
            if let (Some(&a), Some(&b)) = (index.get(id), index.get(&n)) {
                edges.insert((*id, n));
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
        .filter(|t| {
            all || t
                .iter()
                .any(|&i| tasks[i].1.is_open() || merge[&tasks[i].0] == "unmerged")
        })
        .collect();
    trees.sort_by_key(|t| (std::cmp::Reverse(t.len()), t[0]));
    let quoted = |v: &[String]| -> String {
        let v: Vec<String> = v.iter().map(|g| format!("\"{}\"", escape(g))).collect();
        v.join(",")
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
            let planned = in_session.contains(id);
            let blocked = g.next(*id, Dir::BlockedBy).iter().any(|b| {
                g.pic(*b).is_some_and(Pic::is_open)
                    || (merge.get(b) == Some(&"unmerged") && !planned)
            });
            nodes.push(format!(
                "{{\"id\":{id},\"title\":\"{}\",\"state\":\"{}\",\"tags\":[{}],\"root\":\"{}\",\"projects\":[{}],\"size\":{},\"body\":\"{}\",\"notes\":[{}],\"merge\":\"{}\",\"blocked\":{blocked}}}",
                escape(&t.title),
                pic.name(),
                quoted(&t.tags),
                escape(&index::label(home_of, home)),
                quoted(&projects(t, home_of, home)),
                tree.len(),
                escape(&t.description()),
                notes.join(","),
                merge[id]
            ));
        }
    }
    let edges: Vec<String> = edges
        .iter()
        .filter(|(a, b)| shown.contains(a) && shown.contains(b))
        .map(|(a, b)| format!("[{a},{b}]"))
        .collect();
    let render = |s: &Session| {
        let tasks: Vec<String> = s
            .tasks
            .iter()
            .filter(|(t, _)| index.contains_key(t))
            .map(|(t, st)| format!("{{\"id\":{t},\"status\":\"{}\"}}", st.name()))
            .collect();
        let ended = s.ended.map_or(String::new(), |e| format!(",\"ended\":{e}"));
        format!(
            "{{\"id\":{},\"root\":\"{}\",\"at\":{}{ended},\"tasks\":[{}]}}",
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
    let history: Vec<String> = ended.into_iter().map(render).collect();
    let listening: BTreeSet<String> = listening.iter().map(|r| index::label(r, home)).collect();
    let listening: Vec<String> = listening.into_iter().collect();
    format!(
        "{{\"nodes\":[{}],\"edges\":[{}],\"sessions\":[{}],\"history\":[{}],\"listening\":[{}]}}",
        nodes.join(","),
        edges.join(","),
        running.join(","),
        history.join(","),
        quoted(&listening)
    )
}

/// The merge state of a task against the ref. `in_base` is `None` without a ref, `Some(None)` for a
/// task the ref does not have.
fn merge_of(pic: Pic, t: &Task, in_base: Option<Option<&Task>>) -> &'static str {
    let closed = matches!(pic, Pic::Done | Pic::Rip);
    match (in_base, closed) {
        (None, true) => "merged",
        (None, false) => "open",
        (Some(b), true) => {
            if b.is_some_and(|b| matches!(b.pic, Some(Pic::Done | Pic::Rip))) {
                "merged"
            } else {
                "unmerged"
            }
        }
        (Some(None), false) => "new",
        (Some(Some(b)), false) => {
            if b.lines == t.lines {
                "open"
            } else {
                "changed"
            }
        }
    }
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
                "tf live: {} shares {n} task id(s) with {}: of those only the tasks of {} are drawn (see `tf sync`)",
                dropped.display(),
                kept.display(),
                kept.display()
            )
        })
        .collect()
}

/// The status of a task of a session, as the agent reports it: `pending` until it does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Status {
    Pending,
    Working,
    Blocked,
    Done,
}

impl Status {
    fn name(self) -> &'static str {
        match self {
            Status::Pending => "pending",
            Status::Working => "working",
            Status::Blocked => "blocked",
            Status::Done => "done",
        }
    }

    fn parse(s: &str) -> Option<Status> {
        [Status::Working, Status::Blocked, Status::Done]
            .into_iter()
            .find(|st| st.name() == s)
    }
}

/// A session: the tasks an agent works, in the order of its plan, and the time of its last word.
/// The first of them, the goal, names it; `root` is the home folder of the `.tf` the agent works
/// in, which is where the plays of the page for that project go. Several sessions run side by
/// side. `ended` is the time it ended: it is then in the history, not running. It lives in memory
/// only.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Session {
    id: u64,
    root: PathBuf,
    tasks: Vec<(u64, Status)>,
    at: u64,
    ended: Option<u64>,
}

/// The ended sessions the server keeps; the oldest go out first.
const HISTORY: usize = 50;

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// What the server holds: the last read of every source, the sessions, the graphs made of both
/// (the open trees, and all) and their version, which grows with every change.
struct State {
    version: u64,
    sources: Vec<Source>,
    /// `$HOME`: the names of the projects on the page are relative to it.
    home: Option<PathBuf>,
    sessions: Vec<Session>,
    /// The tasks the owner picked on the page (multiselect); an agent reads the ones of its
    /// project with `tf session picked`. Not part of the graph: a change of them is no `graph`
    /// event.
    picked: Vec<u64>,
    /// The plays of the page (the play button) for each home folder, oldest first: each is the
    /// tasks of one click that live there. An agent of that project takes them with
    /// `tf session wait`.
    plays: HashMap<PathBuf, VecDeque<Vec<u64>>>,
    /// The `tf session wait` requests that are pending, by home folder: an agent listens for a
    /// play there, with or without a session.
    waiting: HashMap<PathBuf, usize>,
    open: String,
    all: String,
}

impl State {
    fn new(sources: Vec<Source>, home: Option<PathBuf>) -> State {
        let mut st = State {
            version: 1,
            sources,
            home,
            sessions: Vec::new(),
            picked: Vec::new(),
            plays: HashMap::new(),
            waiting: HashMap::new(),
            open: String::new(),
            all: String::new(),
        };
        st.render();
        st
    }

    /// The home folders where a play is taken: an agent waits there, or a session runs there.
    fn listeners(&self) -> BTreeSet<PathBuf> {
        let waiting = self.waiting.iter().filter(|(_, n)| **n > 0).map(|(r, _)| r);
        let running = self.sessions.iter().filter(|s| s.ended.is_none());
        waiting
            .cloned()
            .chain(running.map(|s| s.root.clone()))
            .collect()
    }

    /// Makes the graphs again; true when the picture changed.
    fn render(&mut self) -> bool {
        let (home, listening) = (self.home.as_deref(), self.listeners());
        let all = graph_json(&self.sources, home, &self.sessions, &listening, true);
        let changed = all != self.all;
        if changed {
            self.open = graph_json(&self.sources, home, &self.sessions, &listening, false);
            self.all = all;
        }
        changed
    }

    /// Renders again and, when the picture changed, tells the pages.
    fn render_and_tell(&mut self, shared: &Shared) {
        if self.render() {
            self.version += 1;
            shared.changed.notify_all();
        }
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

    /// Whether a session runs in the home folder `root`.
    fn runs_in(&self, root: &Path) -> bool {
        self.sessions
            .iter()
            .any(|s| s.ended.is_none() && s.root == root)
    }

    /// Registers a session over `ids` (unknown ids are skipped); the first known one is its goal.
    /// `root` is the home folder the agent works in; without it, the one of the goal.
    fn start(&mut self, ids: &[u64], root: Option<&Path>) -> Result<u64, &'static str> {
        let mut tasks: Vec<(u64, Status)> = Vec::new();
        for &id in ids.iter().filter(|&&id| self.known(id)) {
            if !tasks.iter().any(|(t, _)| *t == id) {
                tasks.push((id, Status::Pending));
            }
        }
        let goal = tasks.first().ok_or("no known task in the list")?.0;
        let root = match root {
            Some(r) => r.to_path_buf(),
            None => self.owner(goal).unwrap_or(Path::new("")).to_path_buf(),
        };
        let s = Session {
            id: goal,
            root: root.clone(),
            tasks,
            at: now(),
            ended: None,
        };
        // a goal that starts again replaces its running session and its place in the history
        self.sessions.retain(|x| x.id != goal);
        self.sessions.push(s);
        self.unpick(&root);
        Ok(goal)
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
    fn update(&mut self, goal: u64, body: &str) -> Result<(), &'static str> {
        let w: Vec<&str> = body.split_whitespace().collect();
        let known = match w.as_slice() {
            ["add", id] => id.parse().is_ok_and(|id| self.known(id)),
            _ => true,
        };
        let s = self
            .sessions
            .iter_mut()
            .find(|s| s.id == goal && s.ended.is_none())
            .ok_or("no such session")?;
        match w.as_slice() {
            ["add", id] => {
                let id: u64 = id.parse().map_err(|_| "bad task id")?;
                if !known {
                    return Err("unknown task");
                }
                if !s.tasks.iter().any(|(t, _)| *t == id) {
                    s.tasks.push((id, Status::Pending));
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
            }
            _ => return Err("body is `<task> <status>` or `add <task>`"),
        }
        s.at = now();
        Ok(())
    }

    fn end(&mut self, goal: u64) -> Result<(), &'static str> {
        let s = self
            .sessions
            .iter_mut()
            .find(|s| s.id == goal && s.ended.is_none())
            .ok_or("no such session")?;
        s.ended = Some(now());
        let root = s.root.clone();
        // the picks and the plays of a project are for its sessions: gone with the last of them
        if !self.runs_in(&root) {
            self.unpick(&root);
            self.plays.remove(&root);
        }
        // the oldest ended ones go out
        while self.sessions.iter().filter(|s| s.ended.is_some()).count() > HISTORY {
            let oldest = (0..self.sessions.len())
                .filter(|&i| self.sessions[i].ended.is_some())
                .min_by_key(|&i| self.sessions[i].ended);
            self.sessions.remove(oldest.unwrap());
        }
        Ok(())
    }
}

struct Shared {
    state: Mutex<State>,
    changed: Condvar,
    /// The pages that are connected: the open `/events` streams.
    pages: AtomicUsize,
    /// The unix time the browser was last opened for this server; 0 when never.
    opened: AtomicU64,
}

fn respond(s: &mut TcpStream, status: &str, ctype: &str, body: &[u8]) -> std::io::Result<()> {
    write!(
        s,
        "HTTP/1.1 {status}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    s.write_all(body)
}

fn events(s: &mut TcpStream, shared: &Shared) -> std::io::Result<()> {
    /// A page is connected while its stream is served.
    struct Page<'a>(&'a AtomicUsize);
    impl Drop for Page<'_> {
        fn drop(&mut self) {
            self.0.fetch_sub(1, Ordering::SeqCst);
        }
    }
    shared.pages.fetch_add(1, Ordering::SeqCst);
    let _page = Page(&shared.pages);
    s.write_all(
        b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
    )?;
    let mut seen = shared.state.lock().unwrap().version;
    s.write_all(b": tf live\n\n")?;
    loop {
        let (guard, timeout) = shared
            .changed
            .wait_timeout_while(shared.state.lock().unwrap(), KEEP_ALIVE, |st| {
                st.version == seen
            })
            .unwrap();
        if timeout.timed_out() {
            drop(guard);
            s.write_all(b": keep-alive\n\n")?;
        } else {
            seen = guard.version;
            drop(guard);
            s.write_all(format!("event: graph\ndata: {seen}\n\n").as_bytes())?;
        }
        s.flush()?;
    }
}

/// The largest body a request may carry: a list of ids, never more.
const MAX_BODY: usize = 64 * 1024;

/// The ids of a body: numbers divided by spaces or commas; None when a word is no number.
fn ids_of(body: &str) -> Option<Vec<u64>> {
    body.split(|c: char| c.is_whitespace() || c == ',')
        .filter(|w| !w.is_empty())
        .map(|w| w.parse::<u64>().ok())
        .collect()
}

/// `POST /session` (body: the ids of the plan, the first is the goal; the `Tf-Root` header is the
/// home folder the agent works in), `POST /session/<goal>/update` (body: `<task> <status>` or
/// `add <task>`) and `DELETE /session/<goal>`. The sessions go to the page inside the graph, so a
/// change of them is a `graph` event like any other.
fn session(
    s: &mut TcpStream,
    shared: &Shared,
    method: &str,
    path: &str,
    body: &str,
    root: Option<&Path>,
) -> std::io::Result<()> {
    let parts: Vec<&str> = path.trim_start_matches('/').split('/').collect();
    let result = {
        let mut st = shared.state.lock().unwrap();
        let r = match (method, parts.as_slice()) {
            ("POST", ["session"]) => match ids_of(body) {
                Some(ids) => st.start(&ids, root).map(|g| g.to_string()),
                None => Err("body is the ids of the plan"),
            },
            ("POST", ["session", goal, "update"]) => goal
                .parse()
                .map_err(|_| "bad session id")
                .and_then(|g| st.update(g, body))
                .map(|_| "ok".to_string()),
            ("DELETE", ["session", goal]) => goal
                .parse()
                .map_err(|_| "bad session id")
                .and_then(|g| st.end(g))
                .map(|_| "ok".to_string()),
            _ => Err("not found"),
        };
        if r.is_ok() {
            st.render_and_tell(shared);
        }
        r
    };
    match result {
        Ok(text) => respond(s, "200 OK", "text/plain", text.as_bytes()),
        Err("not found" | "no such session") => {
            respond(s, "404 Not Found", "text/plain", b"not found")
        }
        Err(e) => respond(s, "400 Bad Request", "text/plain", e.as_bytes()),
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

/// The longest `wait` a request may ask for, in seconds.
const MAX_WAIT: u64 = 600;

/// `POST /play` (body: the ids of one click on the play button) and `GET /play[?wait=<secs>]`
/// with a `Tf-Root` header. A play is for the agents of the project its tasks live in: the ids
/// are split by home folder and queued there, and an agent takes the oldest play of its own home
/// folder, the ids on one line, or `204` when there is none (after the wait). A click is refused
/// as a whole when a project it touches has no agent listening. The ids no file has are skipped.
fn play(
    s: &mut TcpStream,
    shared: &Shared,
    method: &str,
    query: &str,
    body: &str,
    root: Option<&Path>,
) -> std::io::Result<()> {
    let mut st = shared.state.lock().unwrap();
    match method {
        "POST" => {
            let Some(ids) = ids_of(body) else {
                return respond(
                    s,
                    "400 Bad Request",
                    "text/plain",
                    b"body is the played ids",
                );
            };
            let mut groups: Vec<(PathBuf, Vec<u64>)> = Vec::new();
            for id in ids {
                let Some(r) = st.owner(id).map(Path::to_path_buf) else {
                    continue;
                };
                match groups.iter_mut().find(|(g, _)| *g == r) {
                    Some((_, v)) if !v.contains(&id) => v.push(id),
                    Some(_) => {}
                    None => groups.push((r, vec![id])),
                }
            }
            if groups.is_empty() {
                return respond(s, "400 Bad Request", "text/plain", b"no known task");
            }
            let listeners = st.listeners();
            let deaf: Vec<String> = groups
                .iter()
                .filter(|(r, _)| !listeners.contains(r))
                .map(|(r, _)| index::label(r, st.home.as_deref()))
                .collect();
            if !deaf.is_empty() {
                let text = format!("no agent is listening in {}", deaf.join(", "));
                return respond(s, "409 Conflict", "text/plain", text.as_bytes());
            }
            for (r, ids) in groups {
                st.plays.entry(r).or_default().push_back(ids);
            }
            shared.changed.notify_all();
            respond(s, "200 OK", "text/plain", b"ok")
        }
        "GET" => {
            let Some(root) = root else {
                let text = b"the Tf-Root header names the home folder of the agent";
                return respond(s, "400 Bad Request", "text/plain", text);
            };
            let wait: u64 = query
                .split('&')
                .find_map(|p| p.strip_prefix("wait=")?.parse().ok())
                .unwrap_or(0)
                .min(MAX_WAIT);
            let none = |st: &State| st.plays.get(root).is_none_or(VecDeque::is_empty);
            if wait > 0 && none(&st) {
                // an agent that waits is listening: the page learns it from the graph
                *st.waiting.entry(root.to_path_buf()).or_default() += 1;
                st.render_and_tell(shared);
                st = shared
                    .changed
                    .wait_timeout_while(st, Duration::from_secs(wait), |st| none(st))
                    .unwrap()
                    .0;
                if let Some(n) = st.waiting.get_mut(root) {
                    *n = n.saturating_sub(1);
                }
                st.waiting.retain(|_, n| *n > 0);
                st.render_and_tell(shared);
            }
            match st.plays.get_mut(root).and_then(VecDeque::pop_front) {
                Some(ids) => {
                    let line: Vec<String> = ids.iter().map(u64::to_string).collect();
                    respond(
                        s,
                        "200 OK",
                        "text/plain",
                        format!("{}\n", line.join(" ")).as_bytes(),
                    )
                }
                None => respond(s, "204 No Content", "text/plain", b""),
            }
        }
        _ => respond(s, "405 Method Not Allowed", "text/plain", b"GET or POST"),
    }
}

/// `GET /ping`: says that this is a tf live, its version, its pid, how many pages are connected
/// and how long ago the browser was opened for it (`opened=` in seconds, nothing when never).
fn ping_text(shared: &Shared) -> String {
    let opened = match shared.opened.load(Ordering::SeqCst) {
        0 => String::new(),
        at => now().saturating_sub(at).to_string(),
    };
    format!(
        "tf live\nversion={}\npid={}\npages={}\nopened={opened}\n",
        version::text(),
        std::process::id(),
        shared.pages.load(Ordering::SeqCst)
    )
}

fn handle(mut s: TcpStream, shared: &Shared) -> std::io::Result<()> {
    let mut reader = BufReader::new(s.try_clone()?);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    // of the headers only the length of the body and the home folder of the agent are of use
    let mut length = 0;
    let mut root: Option<PathBuf> = None;
    loop {
        let mut h = String::new();
        if reader.read_line(&mut h)? == 0 || h.trim().is_empty() {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            if k.eq_ignore_ascii_case("content-length") {
                length = v.trim().parse().unwrap_or(0);
            } else if k.eq_ignore_ascii_case("tf-root") && !v.trim().is_empty() {
                root = Some(PathBuf::from(v.trim()));
            }
        }
    }
    let root = root.as_deref();
    let mut parts = line.split_whitespace();
    let (method, target) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    let path = target.split('?').next().unwrap_or("");
    let query = target.split_once('?').map_or("", |(_, q)| q);
    let posts = ["/play", "/pick", "/session", "/opened"];
    if posts.contains(&path) || path.starts_with("/session/") {
        if length > MAX_BODY {
            return respond(&mut s, "413 Payload Too Large", "text/plain", b"too large");
        }
        let mut body = vec![0; length];
        reader.read_exact(&mut body)?;
        let body = String::from_utf8_lossy(&body);
        return match path {
            "/play" => play(&mut s, shared, method, query, &body, root),
            "/pick" => pick(&mut s, shared, method, &body, root),
            "/opened" => {
                shared.opened.store(now(), Ordering::SeqCst);
                respond(&mut s, "200 OK", "text/plain", b"ok")
            }
            _ => session(&mut s, shared, method, path, &body, root),
        };
    }
    if method != "GET" {
        return respond(&mut s, "405 Method Not Allowed", "text/plain", b"GET only");
    }
    match path {
        "/" | "/index.html" => respond(
            &mut s,
            "200 OK",
            "text/html; charset=utf-8",
            live_assets::INDEX_HTML,
        ),
        "/tf_live.js" => respond(&mut s, "200 OK", "text/javascript", live_assets::JS),
        "/tf_live_bg.wasm" => respond(&mut s, "200 OK", "application/wasm", live_assets::WASM),
        "/ping" => respond(&mut s, "200 OK", "text/plain", ping_text(shared).as_bytes()),
        "/graph" => {
            let all = query.split('&').any(|p| p == "all=1");
            let st = shared.state.lock().unwrap();
            let json = if all { st.all.clone() } else { st.open.clone() };
            drop(st);
            respond(&mut s, "200 OK", "application/json", json.as_bytes())
        }
        "/events" => events(&mut s, shared),
        _ => respond(&mut s, "404 Not Found", "text/plain", b"not found"),
    }
}

/// Starts the poller and the accept loop on `listener`; `source` reads the current sources.
/// Returns once both threads run; the threads live as long as the process.
fn serve<F>(
    listener: TcpListener,
    mut source: F,
    poll: Duration,
    home: Option<PathBuf>,
) -> Result<(), String>
where
    F: FnMut() -> Result<Vec<Source>, String> + Send + 'static,
{
    let first = source()?;
    let mut said = shared_ids(&first);
    said.iter().for_each(|l| eprintln!("{l}"));
    let shared = Arc::new(Shared {
        state: Mutex::new(State::new(first, home)),
        changed: Condvar::new(),
        pages: AtomicUsize::new(0),
        opened: AtomicU64::new(0),
    });
    let poller = Arc::clone(&shared);
    thread::spawn(move || {
        let mut failing = false;
        loop {
            thread::sleep(poll);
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
        eprintln!("tf live: cannot run `{opener}`, open {url} yourself");
    }
}

/// What the reader keeps of a file between the polls.
struct Cached {
    text: String,
    doc: Document,
    base: Option<Document>,
    /// The ref the base is read from; None outside git, or when the ref does not have the file.
    git_ref: Option<String>,
    /// The poll the base was read at, and the one the ref was resolved at.
    base_at: u64,
    ref_at: u64,
}

/// The reader of the sources: the registered `.tf` of `home` (the index is read on every poll),
/// each from the disk, with the ref of its own repository as the base of the merge. What cannot be
/// read is said once per streak and left out; the other files are still read.
struct Reader {
    home: PathBuf,
    /// `--ref`: used in the repositories that have it.
    git_ref: Option<String>,
    polls: u64,
    cache: HashMap<PathBuf, Cached>,
    said: BTreeSet<String>,
}

impl Reader {
    fn new(home: PathBuf, git_ref: Option<String>) -> Reader {
        Reader {
            home,
            git_ref,
            polls: 0,
            cache: HashMap::new(),
            said: BTreeSet::new(),
        }
    }

    /// The ref of the merge for the file at `path`: `--ref` when its repository has it, else the
    /// tip of the default branch; None outside git and for a file that is only local (not in the
    /// ref). A note says why there are no markers.
    fn resolve(&self, path: &Path, notes: &mut BTreeSet<String>) -> Option<String> {
        let root = tfmd::repo_root(path.parent()?)?;
        let wanted = self.git_ref.clone().filter(|r| tfmd::ref_exists(path, r));
        let r = match wanted {
            Some(r) => r,
            None => match tfmd::default_branch_ref(&root) {
                Ok(r) => r,
                Err(e) => {
                    notes.insert(format!("tf live: {}: {e}", root.display()));
                    return None;
                }
            },
        };
        if tfmd::tracked_at_ref(path, &r) {
            return Some(r);
        }
        if tfmd::ref_exists(path, &r) {
            notes.insert(format!(
                "tf live: {} is not in {r}, no markers are drawn",
                path.display()
            ));
        }
        None
    }

    fn read(&mut self) -> Vec<Source> {
        self.polls += 1;
        let mut notes = BTreeSet::new();
        let mut out = Vec::new();
        for root in index::roots(&self.home, &index::read(&self.home)) {
            let path = index::tf_md(&root);
            let text = match std::fs::read_to_string(&path) {
                Ok(t) => t,
                Err(e) => {
                    notes.insert(format!("tf live: {}: {e}", path.display()));
                    continue;
                }
            };
            let old = self.cache.get(&root);
            let changed = old.is_none_or(|c| c.text != text);
            let resolve = old.is_none_or(|c| self.polls - c.ref_at >= REF_EVERY);
            let rebase =
                changed || resolve || old.is_none_or(|c| self.polls - c.base_at >= BASE_EVERY);
            let (git_ref, ref_at) = match old {
                Some(c) if !resolve => (c.git_ref.clone(), c.ref_at),
                _ => (self.resolve(&path, &mut notes), self.polls),
            };
            let (base, base_at) = match old {
                Some(c) if !rebase => (c.base.clone(), c.base_at),
                _ => {
                    let read = git_ref
                        .as_deref()
                        .map(|r| tfmd::read_at_ref(&path, r))
                        .unwrap_or(Ok(None));
                    match read {
                        Ok(text) => (text.map(|t| Document::parse(&t)), self.polls),
                        Err(e) => {
                            notes.insert(format!("tf live: {e}"));
                            (None, self.polls)
                        }
                    }
                }
            };
            let doc = match old {
                Some(c) if !changed => c.doc.clone(),
                _ => Document::parse(&text),
            };
            out.push(Source {
                root: root.clone(),
                doc: doc.clone(),
                base: base.clone(),
            });
            self.cache.insert(
                root,
                Cached {
                    text,
                    doc,
                    base,
                    git_ref,
                    base_at,
                    ref_at,
                },
            );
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
    let result = if opts.stop {
        stop()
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

/// The record of the running server: `port=` and `pid=` in `$HOME/.tf/.live`.
pub fn record(home: &Path) -> PathBuf {
    home.join(".tf").join(".live")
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
    pages: usize,
    /// The seconds since the browser was opened for it.
    opened: Option<u64>,
}

/// One request to `127.0.0.1:port`: the status and the body; None when nothing answers.
fn request(port: u16, method: &str, path: &str) -> Option<(u16, String)> {
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let mut s = TcpStream::connect_timeout(&addr, Duration::from_secs(2)).ok()?;
    let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
    write!(
        s,
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
    )
    .ok()?;
    let mut out = String::new();
    let _ = s.read_to_string(&mut out);
    let status = out.split_whitespace().nth(1)?.parse().ok()?;
    let body = out.split_once("\r\n\r\n").map_or("", |(_, b)| b);
    Some((status, body.to_string()))
}

/// Asks the port whether a tf live answers there.
fn ping(port: u16) -> Option<Ping> {
    let (status, body) = request(port, "GET", "/ping")?;
    if status != 200 || body.lines().next() != Some("tf live") {
        return None;
    }
    Some(Ping {
        version: field(&body, "version").unwrap_or("").to_string(),
        pid: field(&body, "pid")?.parse().ok()?,
        pages: field(&body, "pages")?.parse().ok()?,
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

/// The browser is opened again only after this many seconds: a page takes a moment to connect.
const OPEN_GRACE: u64 = 10;

/// Says where the server is and opens the browser when no page shows it.
fn announce(port: u16, p: &Ping, opts: &Opts) {
    let url = format!("http://127.0.0.1:{port}/");
    println!("tf live: {url}");
    if p.version != version::text() {
        eprintln!(
            "tf live: the server is tf {}, this is tf {}: `tf live stop` and `tf live` start the new one (the running sessions end with it)",
            p.version,
            version::text()
        );
    }
    let fresh = p.opened.is_some_and(|secs| secs < OPEN_GRACE);
    if !opts.no_open && p.pages == 0 && !fresh {
        let _ = request(port, "POST", "/opened");
        open_browser(&url);
    }
}

/// `tf live`: finds the running server or starts one, detached, and returns.
fn connect(opts: &Opts) -> Result<(), String> {
    let home = index::home().ok_or("tf live: $HOME is not set")?;
    if let Some((port, p)) = running(&home) {
        announce(port, &p, opts);
        return Ok(());
    }
    let tf = home.join(".tf");
    let io = |what: &Path, e: std::io::Error| format!("tf live: {}: {e}", what.display());
    std::fs::create_dir_all(&tf).map_err(|e| io(&tf, e))?;
    // one starts, the others wait for it: the lock is held until this call returns
    let lock_path = tf.join(".live.lock");
    let lock = std::fs::File::create(&lock_path).map_err(|e| io(&lock_path, e))?;
    lock.lock().map_err(|e| io(&lock_path, e))?;
    if let Some((port, p)) = running(&home) {
        announce(port, &p, opts);
        return Ok(());
    }
    let log_path = tf.join(".live.log");
    let log = std::fs::File::create(&log_path).map_err(|e| io(&log_path, e))?;
    let exe = std::env::current_exe().map_err(|e| format!("tf live: {e}"))?;
    let mut cmd = Command::new(exe);
    cmd.args(["live", "--serve"]);
    if let Some(port) = opts.port {
        cmd.args(["--port", &port.to_string()]);
    }
    if let Some(r) = &opts.git_ref {
        cmd.args(["--ref", r]);
    }
    cmd.current_dir(&home)
        .stdin(Stdio::null())
        .stdout(log.try_clone().map_err(|e| io(&log_path, e))?)
        .stderr(log);
    detach(&mut cmd);
    let mut child = cmd.spawn().map_err(|e| format!("tf live: {e}"))?;
    for _ in 0..100 {
        if let Some((port, p)) = running(&home) {
            announce(port, &p, opts);
            return Ok(());
        }
        if let Ok(Some(status)) = child.try_wait() {
            let said = std::fs::read_to_string(&log_path).unwrap_or_default();
            return Err(format!(
                "tf live: the server stopped at once ({status}): {}",
                said.trim()
            ));
        }
        thread::sleep(Duration::from_millis(100));
    }
    Err(format!(
        "tf live: the server did not answer in 10 seconds, see {}",
        log_path.display()
    ))
}

/// Makes the command a process of its own session: it has no terminal and is not in the process
/// group of its caller, so it lives on when the caller, its shell or its agent goes.
#[cfg(unix)]
fn detach(cmd: &mut Command) {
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
fn detach(_cmd: &mut Command) {}

/// `tf live --serve`: the server, in the foreground of the process `tf live` starts detached.
fn run_server(opts: &Opts) -> Result<(), String> {
    let home = index::home().ok_or("tf live: $HOME is not set")?;
    let listener = match opts.port {
        Some(port) => TcpListener::bind(("127.0.0.1", port))
            .map_err(|e| format!("tf live: cannot listen on 127.0.0.1:{port}: {e}"))?,
        // the default port may be taken by something else: any free port then
        None => TcpListener::bind(("127.0.0.1", DEFAULT_PORT))
            .or_else(|_| TcpListener::bind(("127.0.0.1", 0)))
            .map_err(|e| format!("tf live: cannot listen on 127.0.0.1: {e}"))?,
    };
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let mut reader = Reader::new(home.clone(), opts.git_ref.clone());
    serve(
        listener,
        move || Ok(reader.read()),
        POLL,
        Some(home.clone()),
    )?;
    let path = record(&home);
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, format!("port={port}\npid={}\n", std::process::id()))
        .and_then(|_| std::fs::rename(&tmp, &path))
        .map_err(|e| format!("tf live: {}: {e}", path.display()))?;
    eprintln!(
        "tf live: http://127.0.0.1:{port}/ serves the .tf of {} (`tf roots`), tf {}",
        index::file(&home).display(),
        version::text()
    );
    loop {
        thread::park();
    }
}

/// `tf live stop`: stops the server of the record. A record nothing answers for is stale: it is
/// dropped and nothing is killed, so a reused pid is never hit.
fn stop() -> Result<(), String> {
    let home = index::home().ok_or("tf live: $HOME is not set")?;
    let Some((port, p)) = running(&home) else {
        let _ = std::fs::remove_file(record(&home));
        println!("tf live: no live is running");
        return Ok(());
    };
    let killed = Command::new("kill")
        .arg(p.pid.to_string())
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if !killed {
        return Err(format!("tf live: cannot stop pid {} (port {port})", p.pid));
    }
    for _ in 0..30 {
        if ping(port).is_none() {
            let _ = std::fs::remove_file(record(&home));
            println!("tf live: stopped http://127.0.0.1:{port}/");
            return Ok(());
        }
        thread::sleep(Duration::from_millis(100));
    }
    Err(format!(
        "tf live: pid {} still answers on port {port}",
        p.pid
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOC: &str = "## ✅ first \"one\"\n`1` `t`\\\n`>2`\n\n## ⬜ second\n`2`\\\n`<1` `>99`\n\n## ✅ lone\n`3`\n\n## ⬜ small\n`4`\\\n`>5`\n\n## ⬜ end\n`5`\n\n## ✅ big a\n`6`\\\n`>7`\n\n## ⬜ big b\n`7`\\\n`>8`\n\n## ⬜ big c\n`8`\n";
    /// The home of the tests, and the home folder of the one project most of them have.
    const HOME: &str = "/h";
    const P: &str = "/h/dev/p";

    fn src(root: &str, text: &str, base: Option<&str>) -> Source {
        Source {
            root: PathBuf::from(root),
            doc: Document::parse(text),
            base: base.map(Document::parse),
        }
    }

    /// The graph of some sources, with nobody listening.
    fn graph(sources: &[Source], sessions: &[Session], all: bool) -> String {
        let home = Some(Path::new(HOME));
        graph_json(sources, home, sessions, &BTreeSet::new(), all)
    }

    /// The graph of one file, of the project `P`.
    fn one(text: &str, base: Option<&str>, sessions: &[Session], all: bool) -> String {
        graph(&[src(P, text, base)], sessions, all)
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
    fn json_escapes_and_keeps_known_edges() {
        let json = one(DOC, None, &[], true);
        assert!(json.contains("{\"id\":1,\"title\":\"first \\\"one\\\"\",\"state\":\"done\",\"tags\":[\"t\"],\"root\":\"dev/p\",\"projects\":[\"dev/p\"],\"size\":2,\"body\":\"\",\"notes\":[],\"merge\":\"merged\",\"blocked\":false}"), "{json}");
        assert!(json.ends_with(
            "\"edges\":[[1,2],[4,5],[6,7],[7,8]],\"sessions\":[],\"history\":[],\"listening\":[]}"
        ));
    }

    #[test]
    fn json_has_the_body_and_the_notes() {
        let json = one("## ⬜ a\n`1`\n\nSome *words*.\n\n<details><summary>A</summary>\n\nA: noted\n\n</details>\n", None, &[], true);
        assert!(json.contains("\"body\":\"Some *words*.\",\"notes\":[{\"k\":\"A\",\"text\":\"noted\"}],\"merge\":\"open\""), "{json}");
    }

    #[test]
    fn trees_come_biggest_first_and_closed_loners_only_with_all() {
        assert_eq!(ids(&one(DOC, None, &[], false)), [6, 7, 8, 1, 2, 4, 5]);
        assert_eq!(ids(&one(DOC, None, &[], true)), [6, 7, 8, 1, 2, 4, 5, 3]);
        assert_eq!(one(DOC, None, &[], false), one(DOC, None, &[], false));
    }

    fn merges(json: &str) -> HashMap<u64, (String, bool)> {
        json.split("\"sessions\":")
            .next()
            .unwrap()
            .split("{\"id\":")
            .skip(1)
            .map(|n| {
                let id = n.split(',').next().unwrap().parse().unwrap();
                let m = n
                    .split("\"merge\":\"")
                    .nth(1)
                    .unwrap()
                    .split('"')
                    .next()
                    .unwrap()
                    .to_string();
                (id, (m, n.contains("\"blocked\":true")))
            })
            .collect()
    }

    #[test]
    fn merge_is_against_the_ref_and_unmerged_keeps_the_blocked_blocked() {
        let base = "## ✅ a\n`1`\\\n`>2`\n\n## ⬜ b\n`2`\n\n## ⬜ c\n`3`\\\n`>4`\n\n## ⬜ d\n`4`\n\n## ⬜ e\n`5`\n";
        let disk = "## ✅ a\n`1`\\\n`>2`\n\n## ⬜ b\n`2`\n\n## ✅ c\n`3`\\\n`>4`\n\n## ⬜ d\n`4`\n\n## ⬜ e renamed\n`5`\n\n## ⬜ f\n`6`\n";
        let m = merges(&one(disk, Some(base), &[], true));
        assert_eq!(m[&1], ("merged".into(), false));
        assert_eq!(m[&3], ("unmerged".into(), false));
        assert_eq!(m[&4], ("open".into(), true)); // its blocker is closed on disk but not merged
        assert_eq!(m[&2], ("open".into(), false));
        assert_eq!(m[&5].0, "changed");
        assert_eq!(m[&6].0, "new");
        // without a ref every closed task is merged, and the closed blocker does not block
        let m = merges(&one(disk, None, &[], true));
        assert_eq!(m[&3], ("merged".into(), false));
        assert_eq!(m[&4], ("open".into(), false));
    }

    #[test]
    fn an_unmerged_task_keeps_its_tree_in_the_open_picture() {
        let (base, disk) = ("## ⬜ a\n`1`\n", "## ✅ a\n`1`\n");
        assert_eq!(ids(&one(disk, None, &[], false)), Vec::<u64>::new());
        assert_eq!(ids(&one(disk, Some(base), &[], false)), [1]);
    }

    fn session(id: u64, root: &str, tasks: &[(u64, Status)]) -> Session {
        Session {
            id,
            root: PathBuf::from(root),
            tasks: tasks.to_vec(),
            at: 5,
            ended: None,
        }
    }

    #[test]
    fn a_session_unblocks_what_it_plans_and_stays_out_of_the_rest() {
        let base = "## ⬜ a\n`1`\\\n`>2` `>3`\n\n## ⬜ b\n`2`\n\n## ⬜ c\n`3`\n";
        let disk = "## ✅ a\n`1`\\\n`>2` `>3`\n\n## ⬜ b\n`2`\n\n## ⬜ c\n`3`\n";
        let s = session(2, P, &[(2, Status::Working), (7, Status::Pending)]);
        let json = one(disk, Some(base), std::slice::from_ref(&s), true);
        let m = merges(&json);
        assert_eq!(m[&1].0, "unmerged");
        assert!(!m[&2].1, "planned: the unmerged blocker does not block it");
        assert!(m[&3].1, "not planned: it stays blocked");
        // the unknown task 7 is left out of the sessions the page gets
        assert!(json.ends_with("\"sessions\":[{\"id\":2,\"root\":\"dev/p\",\"at\":5,\"tasks\":[{\"id\":2,\"status\":\"working\"}]}],\"history\":[],\"listening\":[]}"), "{json}");
    }

    /// Two projects and the home: `a` has a task blocked by one of `b`, and both have a task 7.
    fn world() -> Vec<Source> {
        vec![
            src(HOME, "## ⬜ home\n`100`\\\n`/dev/b`\n", None),
            src(
                "/h/dev/a",
                "## ⬜ a one\n`10`\\\n`<20`\n\n## ⬜ a seven\n`7`\n",
                Some("## ⬜ a one\n`10`\\\n`<20`\n"),
            ),
            src(
                "/h/dev/b",
                "## ✅ b one\n`20`\\\n`/sub` `/`\n\n## ⬜ b seven\n`7`\n",
                Some("## ⬜ b one\n`20`\n"),
            ),
            src("/srv/x", "## ⬜ far\n`30`\n", None),
        ]
    }

    fn node(json: &str, id: u64) -> String {
        let from = json.find(&format!("{{\"id\":{id},\"title\"")).unwrap();
        json[from..].split("\"size\"").next().unwrap().to_string()
    }

    #[test]
    fn the_tasks_of_every_source_are_one_picture_with_links_across_them() {
        let json = graph(&world(), &[], true);
        // the tree of the link across the files comes first: it is the biggest
        assert_eq!(ids(&json), [10, 20, 100, 7, 30]);
        assert!(json.contains("\"edges\":[[20,10]]"), "{json}");
        let m = merges(&json);
        assert_eq!(
            m[&20].0, "unmerged",
            "against the ref of its own repository"
        );
        assert!(m[&10].1, "blocked by the unmerged task of the other file");
        assert_eq!(m[&7].0, "new", "the 7 of `a`, the first source that has it");
        assert_eq!(m[&100].0, "open", "no ref for the home");
        assert!(json.matches("\"id\":7,").count() == 1);
        assert_eq!(
            shared_ids(&world()),
            ["tf live: /h/dev/b/.tf/tf.md shares 1 task id(s) with /h/dev/a/.tf/tf.md: of those only the tasks of /h/dev/a/.tf/tf.md are drawn (see `tf sync`)"]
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
        let header = match root {
            "" => String::new(),
            r => format!("Tf-Root: {r}\r\n"),
        };
        write!(
            s,
            "{method} {path} HTTP/1.1\r\nHost: x\r\n{header}Content-Length: {}\r\n\r\n{body}",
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

    /// A server over `sources`; returns its port.
    fn server(sources: Vec<Source>) -> u16 {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        serve(
            listener,
            move || Ok(sources.clone()),
            Duration::from_millis(20),
            Some(PathBuf::from(HOME)),
        )
        .unwrap();
        port
    }

    fn get(port: u16, path: &str) -> String {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(s, "GET {path} HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
        let mut out = Vec::new();
        s.read_to_end(&mut out).unwrap();
        String::from_utf8_lossy(&out).into_owned()
    }

    #[test]
    fn sessions_start_update_and_end_through_the_server() {
        let port = server(vec![src(P, DOC, None)]);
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
        assert!(call(port, "POST", "/session", "2 4 99 2").ends_with("\r\n\r\n2"));
        assert!(
            sessions(port).contains("\"root\":\"dev/p\",\"at\":"),
            "with no header the session is of the project of its goal"
        );
        assert!(sessions(port).contains(
            "\"tasks\":[{\"id\":2,\"status\":\"pending\"},{\"id\":4,\"status\":\"pending\"}]"
        ));
        assert!(call(port, "POST", "/session/2/update", "4 working").starts_with("HTTP/1.1 200"));
        assert!(call(port, "POST", "/session/2/update", "add 5").starts_with("HTTP/1.1 200"));
        assert!(call(port, "POST", "/session/2/update", "add 99").starts_with("HTTP/1.1 400"));
        assert!(
            call(port, "POST", "/session/2/update", "8 done").starts_with("HTTP/1.1 400"),
            "not in the session"
        );
        assert!(call(port, "POST", "/session/2/update", "4 odd").starts_with("HTTP/1.1 400"));
        assert!(call(port, "POST", "/session/9/update", "4 done").starts_with("HTTP/1.1 404"));
        let now = sessions(port);
        assert!(
            now.contains("{\"id\":4,\"status\":\"working\"},{\"id\":5,\"status\":\"pending\"}"),
            "{now}"
        );
        assert!(now.ends_with("\"listening\":[\"dev/p\"]}"), "{now}");
        assert!(call(port, "DELETE", "/session/2", "").starts_with("HTTP/1.1 200"));
        assert!(call(port, "DELETE", "/session/2", "").starts_with("HTTP/1.1 404"));
        let ended = sessions(port);
        assert!(
            ended.starts_with("[],\"history\":[{\"id\":2,\"root\":\"dev/p\",\"at\":"),
            "{ended}"
        );
        assert!(ended.contains(",\"ended\":"));
        assert!(
            call(port, "POST", "/session/2/update", "4 done").starts_with("HTTP/1.1 404"),
            "ended is not running"
        );
        // the same goal starts again: it runs, and its old entry leaves the history
        assert!(call(port, "POST", "/session", "2").ends_with("\r\n\r\n2"));
        assert!(sessions(port).ends_with("\"history\":[],\"listening\":[\"dev/p\"]}"));
    }

    #[test]
    fn sessions_of_two_projects_run_side_by_side_each_with_its_picks() {
        let (a, b) = ("/h/dev/a", "/h/dev/b");
        let port = server(world());
        assert!(call_as(port, "POST", "/session", "10", a).ends_with("\r\n\r\n10"));
        // an agent of `b` may work a task of `a`: the session is of the project the agent is in
        assert!(call_as(port, "POST", "/session", "20 7", b).ends_with("\r\n\r\n20"));
        let json = get(port, "/graph?all=1");
        assert!(json.contains("{\"id\":10,\"root\":\"dev/a\","), "{json}");
        assert!(json.contains("{\"id\":20,\"root\":\"dev/b\","), "{json}");
        assert!(
            json.ends_with("\"listening\":[\"dev/a\",\"dev/b\"]}"),
            "{json}"
        );
        // the picks of the page go to the agent of the project they live in
        assert!(call(port, "POST", "/pick", "7 20 100 99").starts_with("HTTP/1.1 200"));
        assert!(call(port, "GET", "/pick", "").ends_with("\r\n\r\n7\n20\n100\n"));
        assert!(call_as(port, "GET", "/pick", "", a).ends_with("\r\n\r\n7\n"));
        assert!(call_as(port, "GET", "/pick", "", b).ends_with("\r\n\r\n20\n"));
        assert!(call_as(port, "GET", "/pick", "", HOME).ends_with("\r\n\r\n100\n"));
        // the end of the session of `a` clears its picks only, and `b` goes on
        assert!(call(port, "DELETE", "/session/10", "").starts_with("HTTP/1.1 200"));
        assert!(call(port, "GET", "/pick", "").ends_with("\r\n\r\n20\n100\n"));
        assert!(get(port, "/graph").ends_with("\"listening\":[\"dev/b\"]}"));
        // a session that starts takes its picks with it
        assert!(call_as(port, "POST", "/session", "100", HOME).ends_with("\r\n\r\n100"));
        assert!(call(port, "GET", "/pick", "").ends_with("\r\n\r\n20\n"));
    }

    #[test]
    fn a_play_goes_to_the_agent_of_the_project_of_its_tasks() {
        let (a, b) = ("/h/dev/a", "/h/dev/b");
        let port = server(world());
        // nobody listens: a play is refused, and so is a wait that names no project
        let r = call(port, "POST", "/play", "10");
        assert!(r.starts_with("HTTP/1.1 409") && r.ends_with("no agent is listening in dev/a"));
        assert!(call(port, "GET", "/play", "").starts_with("HTTP/1.1 400"));
        assert!(call_as(port, "POST", "/session", "10", a).ends_with("\r\n\r\n10"));
        assert!(call(port, "POST", "/play", "x").starts_with("HTTP/1.1 400"));
        assert!(call(port, "POST", "/play", "99").starts_with("HTTP/1.1 400"));
        // `b` has no agent: a click that touches it is refused as a whole
        let r = call(port, "POST", "/play", "10 20");
        assert!(r.starts_with("HTTP/1.1 409") && r.ends_with("no agent is listening in dev/b"));
        assert!(call_as(port, "GET", "/play", "", a).starts_with("HTTP/1.1 204"));
        // one click is one entry for each project, the clicks go in order
        assert!(call_as(port, "POST", "/session", "20", b).ends_with("\r\n\r\n20"));
        assert!(call(port, "POST", "/play", "7 99 20 10 7").starts_with("HTTP/1.1 200"));
        assert!(call(port, "POST", "/play", "10").starts_with("HTTP/1.1 200"));
        assert!(call_as(port, "GET", "/play", "", b).ends_with("\r\n\r\n20\n"));
        assert!(call_as(port, "GET", "/play", "", b).starts_with("HTTP/1.1 204"));
        assert!(call_as(port, "GET", "/play", "", a).ends_with("\r\n\r\n7 10\n"));
        assert!(call_as(port, "GET", "/play?wait=1", "", a).ends_with("\r\n\r\n10\n"));
        assert!(call_as(port, "GET", "/play?wait=1", "", a).starts_with("HTTP/1.1 204"));
        // a play that arrives during the wait ends it, for the agent of that project only
        let other = std::thread::spawn(move || call_as(port, "GET", "/play?wait=2", "", b));
        let waiter = std::thread::spawn(move || call_as(port, "GET", "/play?wait=20", "", a));
        std::thread::sleep(Duration::from_millis(200));
        call(port, "POST", "/play", "10");
        assert!(waiter.join().unwrap().ends_with("\r\n\r\n10\n"));
        assert!(other.join().unwrap().starts_with("HTTP/1.1 204"));
        // the plays of a project go with its last session
        call(port, "POST", "/play", "10");
        call(port, "DELETE", "/session/10", "");
        assert!(call_as(port, "GET", "/play", "", a).starts_with("HTTP/1.1 204"));
    }

    #[test]
    fn a_waiting_agent_is_listening_and_takes_a_play_without_a_session() {
        let port = server(world());
        let listening = |v: &str| call(port, "GET", "/graph", "").contains(v);
        assert!(listening("\"listening\":[]}"));
        assert!(call(port, "POST", "/play", "20").starts_with("HTTP/1.1 409"));
        let waiter =
            std::thread::spawn(move || call_as(port, "GET", "/play?wait=20", "", "/h/dev/b"));
        std::thread::sleep(Duration::from_millis(300));
        assert!(listening("\"listening\":[\"dev/b\"]}"));
        assert!(
            call(port, "POST", "/play", "10").starts_with("HTTP/1.1 409"),
            "it listens in `b`, not in `a`"
        );
        assert!(call(port, "POST", "/play", "20").starts_with("HTTP/1.1 200"));
        assert!(waiter.join().unwrap().ends_with("\r\n\r\n20\n"));
        std::thread::sleep(Duration::from_millis(100));
        assert!(listening("\"listening\":[]}"));
    }

    #[test]
    fn a_ping_says_it_is_a_tf_live_and_counts_the_pages() {
        let port = server(vec![src(P, DOC, None)]);
        let p = ping(port).unwrap();
        assert_eq!(
            (p.version.as_str(), p.pid, p.pages, p.opened),
            (version::text().as_str(), std::process::id(), 0, None)
        );
        let mut ev = TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(ev, "GET /events HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
        let mut line = String::new();
        let mut r = BufReader::new(ev.try_clone().unwrap());
        while !line.starts_with(": tf live") {
            line.clear();
            r.read_line(&mut line).unwrap();
        }
        assert_eq!(ping(port).unwrap().pages, 1);
        assert!(call(port, "POST", "/opened", "").starts_with("HTTP/1.1 200"));
        assert!(ping(port).unwrap().opened.is_some_and(|secs| secs < 5));
        // nothing answers on a free port, and something else than a tf live is no tf live
        let free = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = free.local_addr().unwrap().port();
        drop(free);
        assert_eq!(ping(port), None);
    }

    #[test]
    fn the_record_names_the_server_only_while_that_process_answers() {
        let home = std::env::temp_dir().join(format!("tf-live-record-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join(".tf")).unwrap();
        assert_eq!(running(&home), None);
        assert_eq!(recorded_port(&home), None);
        let port = server(vec![src(P, DOC, None)]);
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
        let mut st = State::new(vec![src(P, DOC, None)], Some(PathBuf::from(HOME)));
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
        let o = a(&["--port", "0", "--ref=main", "--no-open"]).unwrap();
        assert_eq!(
            (o.port, o.git_ref.as_deref(), o.no_open, o.serve),
            (Some(0), Some("main"), true, false)
        );
        assert!(a(&["--serve", "--port=1"]).unwrap().serve);
        assert!(a(&["--port", "x"]).is_err() && a(&["--ref"]).is_err() && a(&["go"]).is_err());
        assert!(a(&["stop"]).unwrap().stop);
        assert!(a(&["stop", "--all"]).is_err() && a(&["stop", "x"]).is_err());
    }

    #[test]
    fn serves_the_ui_and_the_graph_and_pushes_changes() {
        let text = Arc::new(Mutex::new(DOC.to_string()));
        let t = Arc::clone(&text);
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        serve(
            listener,
            move || Ok(vec![src(P, &t.lock().unwrap(), None)]),
            Duration::from_millis(20),
            Some(PathBuf::from(HOME)),
        )
        .unwrap();

        let page = get(port, "/");
        assert!(page.starts_with("HTTP/1.1 200 OK") && page.contains("<title>tf live</title>"));
        assert!(get(port, "/tf_live.js").contains("text/javascript"));
        assert!(get(port, "/tf_live_bg.wasm").contains("application/wasm"));
        assert!(get(port, "/nope").starts_with("HTTP/1.1 404"));
        assert!(get(port, "/graph").ends_with(&one(DOC, None, &[], false)));
        assert!(get(port, "/graph?all=1").ends_with(&one(DOC, None, &[], true)));

        let mut ev = TcpStream::connect(("127.0.0.1", port)).unwrap();
        ev.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        write!(ev, "GET /events HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
        let mut r = BufReader::new(ev);
        let mut line = String::new();
        while !line.starts_with(": tf live") {
            line.clear();
            r.read_line(&mut line).unwrap();
        }
        *text.lock().unwrap() = format!("{DOC}\n## ⬜ third\n`9`\n");
        let mut got = String::new();
        while !got.starts_with("event: graph") {
            got.clear();
            r.read_line(&mut got).unwrap();
        }
        assert!(get(port, "/graph").contains("\"id\":9"));
    }

    fn sh(dir: &Path, args: &[&str]) {
        let ok = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["-c", "user.name=t", "-c", "user.email=t@t"])
            .args(args)
            .status()
            .unwrap()
            .success();
        assert!(ok, "git {args:?}");
    }

    #[test]
    fn the_reader_reads_every_registered_file_with_the_base_of_its_own_repository() {
        let home = std::env::temp_dir().join(format!("tf-live-reader-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        let home = home.canonicalize().unwrap();
        let write = |root: &str, text: &str| {
            let d = home.join(root).join(".tf");
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("tf.md"), text).unwrap();
            home.join(root)
        };
        let repo = write("repo", "## ⬜ committed\n`1`\n");
        sh(&repo, &["init", "-q", "-b", "main"]);
        sh(&repo, &["add", "."]);
        sh(&repo, &["commit", "-q", "-m", "one"]);
        write("repo", "## ✅ committed\n`1`\n");
        let plain = write("plain", "## ⬜ plain\n`2`\n");
        index::write(&home, &[repo.clone(), plain.clone(), home.join("gone")]).unwrap();

        let mut reader = Reader::new(home.clone(), None);
        let sources = reader.read();
        let roots: Vec<&Path> = sources.iter().map(|s| s.root.as_path()).collect();
        assert_eq!(
            roots,
            [plain.as_path(), repo.as_path()],
            "in the order of the index"
        );
        assert!(sources[0].base.is_none(), "outside git there is no base");
        let json = graph_json(&sources, Some(&home), &[], &BTreeSet::new(), true);
        assert_eq!(merges(&json)[&1].0, "unmerged");
        assert_eq!(merges(&json)[&2].0, "open");
        assert!(node(&json, 1).ends_with("\"root\":\"repo\",\"projects\":[\"repo\"],"));
        // a new `.tf` in the index and an edit show on the next read; the home joins when it has a file
        let later = write("later", "## ⬜ later\n`3`\n");
        index::add(&home, &[later.clone()]).unwrap();
        write("", "## ⬜ home\n`4`\n");
        write("plain", "## ⬜ plain edited\n`2`\n");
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
        assert!(
            sources[3].base.is_some(),
            "the base is kept between the reads"
        );
        std::fs::remove_dir_all(home).unwrap();
    }
}
