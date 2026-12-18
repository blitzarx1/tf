//! `tf live [--port <n>] [--ref <ref>] [--no-open]`: a local server for the live picture of the task
//! graph. It serves the embedded ui (`live_assets`), the graph as JSON (`/graph`) and the changes
//! of it as server-sent events (`/events`). It is bound to `127.0.0.1` only and never writes
//! `tf.md`.
//!
//! The picture is the `tf.md` on the disk, so an edit shows within a poll. The git ref (by default
//! the tip of the default branch, `--ref` names another) is the base of the merge: a closed task is
//! `merged` when it is closed on the ref too, else `unmerged`, and an open task is `new` or
//! `changed` against it. A `.tf` outside git has no ref and no markers. The port and the pid go to
//! `.tf/.live`, next to `tf.md`.

use crate::live_assets;
use crate::tfmd::graph::{Dir, Graph};
use crate::tfmd::{
    self,
    parser::{Document, Pic},
};
use std::collections::VecDeque;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::process::{Command, ExitCode};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::Duration;

pub const USAGE: &str = "usage: tf live [--port <n>] [--ref <ref>] [--no-open]
       tf live stop [--all]
  stop      stop the live of this project; --all stops every live of the user (the ones that
            registered in ~/.tf/.live.d, started by this version)
  --port    the port on 127.0.0.1 (default 7878)
  --ref     the git ref the merge is judged against (default: the default branch)
  --no-open do not open the browser";
const DEFAULT_PORT: u16 = 7878;
const POLL: Duration = Duration::from_secs(1);
const KEEP_ALIVE: Duration = Duration::from_secs(15);

#[derive(Debug, Default, PartialEq)]
struct Opts {
    port: Option<u16>,
    git_ref: Option<String>,
    no_open: bool,
    stop: bool,
    all: bool,
}

fn parse_args(args: &[String]) -> Result<Opts, ()> {
    let mut o = Opts::default();
    if args.first().map(String::as_str) == Some("stop") {
        o.stop = true;
        return match &args[1..] {
            [] => Ok(o),
            [a] if a == "--all" => {
                o.all = true;
                Ok(o)
            }
            _ => Err(()),
        };
    }
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == "--no-open" {
            o.no_open = true;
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

/// The graph as the ui reads it (`live/src/model.rs`). Tasks without an id or a pic are left out,
/// and so are links to ids that are not in the file. The tasks come grouped by tree (a connected
/// component of the links), the biggest tree first, trees of the same size in the order of their
/// first task in the file, and in file order inside a tree; the ui lays the trees out in that
/// order. The edges are sorted, each from the blocking task to the blocked one. Without `all` only
/// the trees that hold an open task (⬜ ❔ 💤) or an unmerged one are given: the closed tasks nothing
/// waits on are history, not the picture of the work.
///
/// `base` is the document of the ref. Each node has `merge` (`merged`, `unmerged`, `new`, `changed`
/// or `open`, see `merge_of`) and `blocked`: it has an open or an unmerged blocker. Without a base
/// every closed task is `merged` and every open one `open`. An unmerged blocker does not block a
/// task that a session works (a task of `sessions`): the agent plans it after the blocker. The
/// sessions go out as they are, with their tasks that the file has: the running ones in `sessions`,
/// the ended ones (`ended` is set) in `history`, the newest first.
fn graph_json(
    doc: &Document,
    base: Option<&Document>,
    sessions: &[Session],
    waiting: bool,
    all: bool,
) -> String {
    let g = Graph::new(doc);
    let tasks: Vec<_> = doc
        .tasks
        .iter()
        .filter_map(|t| Some((t.id?, t.pic?, t)))
        .collect();
    let index: HashMap<u64, usize> = tasks
        .iter()
        .enumerate()
        .map(|(i, (id, _, _))| (*id, i))
        .collect();
    let base_tasks: HashMap<u64, &tfmd::parser::Task> = base
        .map(|b| b.tasks.iter().filter_map(|t| Some((t.id?, t))).collect())
        .unwrap_or_default();
    let merge: HashMap<u64, &'static str> = tasks
        .iter()
        .map(|(id, pic, t)| {
            (
                *id,
                merge_of(*pic, t, base.map(|_| base_tasks.get(id).copied())),
            )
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
    for (id, _, _) in &tasks {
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
    let mut nodes = Vec::new();
    let mut shown = HashSet::new();
    for tree in &trees {
        for &i in tree {
            let (id, pic, t) = &tasks[i];
            shown.insert(*id);
            let tags: Vec<String> = t
                .tags
                .iter()
                .map(|g| format!("\"{}\"", escape(g)))
                .collect();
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
                "{{\"id\":{id},\"title\":\"{}\",\"state\":\"{}\",\"tags\":[{}],\"size\":{},\"body\":\"{}\",\"notes\":[{}],\"merge\":\"{}\",\"blocked\":{blocked}}}",
                escape(&t.title),
                pic.name(),
                tags.join(","),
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
            "{{\"id\":{},\"at\":{}{ended},\"tasks\":[{}]}}",
            s.id,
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
    format!(
        "{{\"nodes\":[{}],\"edges\":[{}],\"sessions\":[{}],\"history\":[{}],\"listening\":{}}}",
        nodes.join(","),
        edges.join(","),
        running.join(","),
        history.join(","),
        waiting || !running.is_empty()
    )
}

/// The merge state of a task against the ref. `in_base` is `None` without a ref, `Some(None)` for a
/// task the ref does not have.
fn merge_of(
    pic: Pic,
    t: &tfmd::parser::Task,
    in_base: Option<Option<&tfmd::parser::Task>>,
) -> &'static str {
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
/// The first of them, the goal, names it. `ended` is the time it ended or was dropped: it is then
/// in the history, not running. It lives in memory only.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Session {
    id: u64,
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

/// What a poll reads: the document on the disk and, in a repository, the one of the ref (an error
/// of the ref leaves the picture without markers, it does not stop it).
#[derive(Clone)]
struct Loaded {
    doc: Document,
    base: Result<Option<Document>, String>,
}

/// What the server holds: the last read, the sessions, the graphs made of both (the open trees, and
/// all) and their version, which grows with every change.
struct State {
    version: u64,
    loaded: Loaded,
    sessions: Vec<Session>,
    /// The tasks the owner picked on the page (multiselect); the agent reads them with
    /// `tf session picked`. Not part of the graph: a change of them is no `graph` event.
    picked: Vec<u64>,
    /// The plays of the page (the play button), oldest first: each is the tasks of one click. The
    /// agent takes them with `tf session wait`.
    plays: VecDeque<Vec<u64>>,
    /// The `tf session wait` requests that are pending: an agent listens for a play, with or
    /// without a session. The page gets it as `listening`.
    waiting: usize,
    open: String,
    all: String,
}

impl State {
    fn new(loaded: Loaded) -> State {
        let mut st = State {
            version: 1,
            loaded,
            sessions: Vec::new(),
            picked: Vec::new(),
            plays: VecDeque::new(),
            waiting: 0,
            open: String::new(),
            all: String::new(),
        };
        st.render();
        st
    }

    /// Makes the graphs again; true when the picture changed.
    fn render(&mut self) -> bool {
        let base = self.loaded.base.as_ref().ok().and_then(Option::as_ref);
        let all = graph_json(
            &self.loaded.doc,
            base,
            &self.sessions,
            self.waiting > 0,
            true,
        );
        let changed = all != self.all;
        if changed {
            self.open = graph_json(
                &self.loaded.doc,
                base,
                &self.sessions,
                self.waiting > 0,
                false,
            );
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

    fn known(&self, id: u64) -> bool {
        self.loaded.doc.tasks.iter().any(|t| t.id == Some(id))
    }

    /// Registers a session over `ids` (unknown ids are skipped); the first known one is its goal.
    fn start(&mut self, ids: &[u64]) -> Result<u64, &'static str> {
        let mut tasks: Vec<(u64, Status)> = Vec::new();
        for &id in ids.iter().filter(|&&id| self.known(id)) {
            if !tasks.iter().any(|(t, _)| *t == id) {
                tasks.push((id, Status::Pending));
            }
        }
        let goal = tasks.first().ok_or("no known task in the list")?.0;
        let s = Session {
            id: goal,
            tasks,
            at: now(),
            ended: None,
        };
        // a goal that starts again replaces its running session and its place in the history
        self.sessions.retain(|x| x.id != goal);
        self.sessions.push(s);
        self.picked.clear();
        Ok(goal)
    }

    /// `<task> <status>` sets the status of a task of the session, `add <task>` adds a task to it.
    fn update(&mut self, goal: u64, body: &str) -> Result<(), &'static str> {
        let known: Vec<u64> = self.loaded.doc.tasks.iter().filter_map(|t| t.id).collect();
        let s = self
            .sessions
            .iter_mut()
            .find(|s| s.id == goal && s.ended.is_none())
            .ok_or("no such session")?;
        let w: Vec<&str> = body.split_whitespace().collect();
        match w.as_slice() {
            ["add", id] => {
                let id: u64 = id.parse().map_err(|_| "bad task id")?;
                if !known.contains(&id) {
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
        self.picked.clear();
        self.plays.clear();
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
    /// The page, with the title of this project in it.
    index: Vec<u8>,
}

/// The name of the project in the tab: `tf <home folder of the .tf>`, the home of the user as `~`.
fn tab_title(tf_md: &Path, home: Option<&Path>) -> String {
    let folder = tf_md
        .parent()
        .and_then(Path::parent)
        .unwrap_or(Path::new("."));
    let shown = match home.and_then(|h| folder.strip_prefix(h).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_string(),
        Some(rest) => format!("~/{}", rest.display()),
        None => folder.display().to_string(),
    };
    format!("tf {shown}")
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The page with its `<title>` set to `title`.
fn page(title: &str) -> Vec<u8> {
    let html = String::from_utf8_lossy(live_assets::INDEX_HTML);
    html.replace(
        "<title>tf live</title>",
        &format!("<title>{}</title>", html_escape(title)),
    )
    .into_bytes()
}

/// True when a live of this project answers on `port`: the page carries the title of the project.
fn running_on(port: u16, title: &str) -> bool {
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let Ok(mut s) = TcpStream::connect_timeout(&addr, Duration::from_secs(2)) else {
        return false;
    };
    let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
    if write!(s, "GET / HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n").is_err() {
        return false;
    }
    let mut out = String::new();
    let _ = s.read_to_string(&mut out);
    out.contains(&format!("<title>{}</title>", html_escape(title)))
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
            s.write_all(b": keep-alive\n\n")?;
        } else {
            seen = guard.version;
            s.write_all(format!("event: graph\ndata: {seen}\n\n").as_bytes())?;
        }
        s.flush()?;
    }
}

/// The largest body a request may carry: a list of ids, never more.
const MAX_BODY: usize = 64 * 1024;

/// `POST /session` (body: the ids of the plan, the first is the goal), `POST /session/<goal>/update`
/// (body: `<task> <status>` or `add <task>`) and `DELETE /session/<goal>`. The sessions go to the
/// page inside the graph, so a change of them is a `graph` event like any other.
fn session(
    s: &mut TcpStream,
    shared: &Shared,
    method: &str,
    path: &str,
    body: &str,
) -> std::io::Result<()> {
    let parts: Vec<&str> = path.trim_start_matches('/').split('/').collect();
    let result = {
        let mut st = shared.state.lock().unwrap();
        let r = match (method, parts.as_slice()) {
            ("POST", ["session"]) => match body
                .split(|c: char| c.is_whitespace() || c == ',')
                .filter(|w| !w.is_empty())
                .map(|w| w.parse::<u64>())
                .collect::<Result<Vec<_>, _>>()
            {
                Ok(ids) => st.start(&ids).map(|g| g.to_string()),
                Err(_) => Err("body is the ids of the plan"),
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
        if r.is_ok() && st.render() {
            st.version += 1;
            shared.changed.notify_all();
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
/// per line). The ids the file does not have are skipped.
fn pick(s: &mut TcpStream, shared: &Shared, method: &str, body: &str) -> std::io::Result<()> {
    let mut st = shared.state.lock().unwrap();
    match method {
        "POST" => {
            let ids: Result<Vec<u64>, _> = body
                .split(|c: char| c.is_whitespace() || c == ',')
                .filter(|w| !w.is_empty())
                .map(|w| w.parse::<u64>())
                .collect();
            match ids {
                Ok(ids) => {
                    st.picked = ids.into_iter().filter(|&id| st.known(id)).collect();
                    respond(s, "200 OK", "text/plain", b"ok")
                }
                Err(_) => respond(
                    s,
                    "400 Bad Request",
                    "text/plain",
                    b"body is the picked ids",
                ),
            }
        }
        "GET" => {
            let text: String = st.picked.iter().map(|id| format!("{id}\n")).collect();
            respond(s, "200 OK", "text/plain", text.as_bytes())
        }
        _ => respond(s, "405 Method Not Allowed", "text/plain", b"GET or POST"),
    }
}

/// The longest `wait` a request may ask for, in seconds.
const MAX_WAIT: u64 = 600;

/// `POST /play` (body: the ids of one click on the play button; a session must run) and
/// `GET /play[?wait=<secs>]`: the ids of the oldest play on one line, or `204` when there is none
/// (after the wait). The ids the file does not have are skipped.
fn play(
    s: &mut TcpStream,
    shared: &Shared,
    method: &str,
    query: &str,
    body: &str,
) -> std::io::Result<()> {
    let mut st = shared.state.lock().unwrap();
    match method {
        "POST" => {
            let ids: Result<Vec<u64>, _> = body
                .split(|c: char| c.is_whitespace() || c == ',')
                .filter(|w| !w.is_empty())
                .map(|w| w.parse::<u64>())
                .collect();
            let Ok(ids) = ids else {
                return respond(
                    s,
                    "400 Bad Request",
                    "text/plain",
                    b"body is the played ids",
                );
            };
            let ids: Vec<u64> = ids.into_iter().filter(|&id| st.known(id)).collect();
            if ids.is_empty() {
                return respond(s, "400 Bad Request", "text/plain", b"no known task");
            }
            if st.waiting == 0 && !st.sessions.iter().any(|x| x.ended.is_none()) {
                return respond(s, "409 Conflict", "text/plain", b"no agent is listening");
            }
            st.plays.push_back(ids);
            shared.changed.notify_all();
            respond(s, "200 OK", "text/plain", b"ok")
        }
        "GET" => {
            let wait: u64 = query
                .split('&')
                .find_map(|p| p.strip_prefix("wait=")?.parse().ok())
                .unwrap_or(0)
                .min(MAX_WAIT);
            let mut st = st;
            if wait > 0 && st.plays.is_empty() {
                // an agent that waits is listening: the page learns it from the graph
                st.waiting += 1;
                st.render_and_tell(shared);
                st = shared
                    .changed
                    .wait_timeout_while(st, Duration::from_secs(wait), |st| st.plays.is_empty())
                    .unwrap()
                    .0;
                st.waiting -= 1;
                st.render_and_tell(shared);
            }
            match st.plays.pop_front() {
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

fn handle(mut s: TcpStream, shared: &Shared) -> std::io::Result<()> {
    let mut reader = BufReader::new(s.try_clone()?);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    // of the headers only the length of the body is of use
    let mut length = 0;
    loop {
        let mut h = String::new();
        if reader.read_line(&mut h)? == 0 || h.trim().is_empty() {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            if k.eq_ignore_ascii_case("content-length") {
                length = v.trim().parse().unwrap_or(0);
            }
        }
    }
    let mut parts = line.split_whitespace();
    let (method, target) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    let path = target.split('?').next().unwrap_or("");
    if path == "/play" {
        if length > MAX_BODY {
            return respond(&mut s, "413 Payload Too Large", "text/plain", b"too large");
        }
        let mut body = vec![0; length];
        reader.read_exact(&mut body)?;
        let query = target.split_once('?').map_or("", |(_, q)| q);
        return play(
            &mut s,
            shared,
            method,
            query,
            &String::from_utf8_lossy(&body),
        );
    }
    if path == "/pick" {
        if length > MAX_BODY {
            return respond(&mut s, "413 Payload Too Large", "text/plain", b"too large");
        }
        let mut body = vec![0; length];
        reader.read_exact(&mut body)?;
        return pick(&mut s, shared, method, &String::from_utf8_lossy(&body));
    }
    if path == "/session" || path.starts_with("/session/") {
        if length > MAX_BODY {
            return respond(&mut s, "413 Payload Too Large", "text/plain", b"too large");
        }
        let mut body = vec![0; length];
        reader.read_exact(&mut body)?;
        return session(
            &mut s,
            shared,
            method,
            path,
            &String::from_utf8_lossy(&body),
        );
    }
    if method != "GET" {
        return respond(&mut s, "405 Method Not Allowed", "text/plain", b"GET only");
    }
    match path {
        "/" | "/index.html" => respond(&mut s, "200 OK", "text/html; charset=utf-8", &shared.index),
        "/tf_live.js" => respond(&mut s, "200 OK", "text/javascript", live_assets::JS),
        "/tf_live_bg.wasm" => respond(&mut s, "200 OK", "application/wasm", live_assets::WASM),
        "/graph" => {
            let all = target
                .split_once('?')
                .is_some_and(|(_, q)| q.split('&').any(|p| p == "all=1"));
            let st = shared.state.lock().unwrap();
            let json = if all { st.all.clone() } else { st.open.clone() };
            drop(st);
            respond(&mut s, "200 OK", "application/json", json.as_bytes())
        }
        "/events" => events(&mut s, shared),
        _ => respond(&mut s, "404 Not Found", "text/plain", b"not found"),
    }
}

/// Starts the poller and the accept loop on `listener`; `source` reads the current documents.
/// Returns once both threads run; the threads live as long as the process.
fn serve<F>(listener: TcpListener, source: F, poll: Duration, index: Vec<u8>) -> Result<(), String>
where
    F: Fn() -> Result<Loaded, String> + Send + 'static,
{
    let first = source()?;
    if let Err(e) = &first.base {
        eprintln!("{e}");
    }
    let shared = Arc::new(Shared {
        state: Mutex::new(State::new(first)),
        changed: Condvar::new(),
        index,
    });
    let poller = Arc::clone(&shared);
    thread::spawn(move || {
        let mut failing = false;
        let mut base_failing = false;
        loop {
            thread::sleep(poll);
            match source() {
                Ok(loaded) => {
                    failing = false;
                    if let (Err(e), false) = (&loaded.base, base_failing) {
                        eprintln!("{e}");
                    }
                    base_failing = loaded.base.is_err();
                    let mut st = poller.state.lock().unwrap();
                    st.loaded = loaded;
                    if st.render() {
                        st.version += 1;
                        poller.changed.notify_all();
                    }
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

/// The reader of the file: the disk, and the ref (the tip of the default branch unless `--ref`
/// names one) as the base of the merge; a `.tf` outside git has no ref.
fn make_source(
    path: &Path,
    git_ref: Option<String>,
) -> Result<(Option<String>, impl Fn() -> Result<Loaded, String>), String> {
    let dir = path.parent().unwrap_or(Path::new("."));
    let git_ref = match (tfmd::repo_root(dir), git_ref) {
        (None, _) => None,
        (Some(_), Some(r)) => Some(r),
        (Some(root), None) => {
            Some(tfmd::default_branch_ref(&root).map_err(|e| format!("tf live: {e}"))?)
        }
    };
    // a `tf.md` that is only local (not in the ref) has no base: no markers, like outside git
    let git_ref = match git_ref {
        Some(r) if tfmd::tracked_at_ref(path, &r) => Some(r),
        Some(r) if tfmd::ref_exists(path, &r) => {
            eprintln!(
                "tf live: {} is not in {r}, no markers are drawn",
                path.display()
            );
            None
        }
        other => other,
    };
    let r = git_ref.clone();
    Ok((git_ref, move || {
        let doc = tfmd::load_ref("live", None).map(|(_, d)| d)?;
        let base = match r.as_deref() {
            Some(r) => tfmd::load_ref("live", Some(r)).map(|(_, d)| Some(d)),
            None => Ok(None),
        };
        Ok(Loaded { doc, base })
    }))
}

pub fn run(args: &[String]) -> ExitCode {
    let Ok(opts) = parse_args(args) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    if opts.stop {
        return match stop(opts.all) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("{e}");
                ExitCode::FAILURE
            }
        };
    }
    match start(opts) {
        Ok(true) => loop {
            thread::park();
        },
        Ok(false) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

/// The registry of the running lives: a file `<port>` with `pid=` and `tf=` (the path of the
/// `tf.md`) in `$HOME/.tf/.live.d`; it lets `stop --all` find the lives of every project.
fn registry_dir() -> Option<std::path::PathBuf> {
    Some(std::path::PathBuf::from(std::env::var_os("HOME")?).join(".tf/.live.d"))
}

/// The value of `key=` in the lines of a `.live` file or a registry entry.
fn field<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines()
        .find_map(|l| Some(l.strip_prefix(key)?.strip_prefix('=')?.trim()))
}

/// Stops the live on `port` with the process `pid`, when it is the live of `title`. Ok(false) when
/// none answers there (a stale record): nothing is killed, so a reused pid is never hit.
fn stop_server(port: u16, pid: u32, title: &str) -> Result<bool, String> {
    if !running_on(port, title) {
        return Ok(false);
    }
    let killed = Command::new("kill")
        .arg(pid.to_string())
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if !killed {
        return Err(format!("tf live: cannot stop pid {pid} (port {port})"));
    }
    for _ in 0..20 {
        if !running_on(port, title) {
            return Ok(true);
        }
        thread::sleep(Duration::from_millis(100));
    }
    Err(format!("tf live: pid {pid} still answers on port {port}"))
}

/// `tf live stop [--all]`: stops the live of this project, or every registered one.
fn stop(all: bool) -> Result<(), String> {
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
    let mut failed = Vec::new();
    let mut stopped = 0;
    let mut report = |tf_md: &Path, port: u16, pid: u32| {
        let title = tab_title(tf_md, home.as_deref());
        let live_file = tf_md.with_file_name(".live");
        match stop_server(port, pid, &title) {
            Ok(true) => {
                stopped += 1;
                println!("tf live: stopped http://127.0.0.1:{port}/ ({title})");
            }
            Ok(false) => println!("tf live: {title} is not running on port {port}, record dropped"),
            Err(e) => {
                failed.push(e);
                return;
            }
        }
        // a record of another run on this port is not ours to remove
        if std::fs::read_to_string(&live_file)
            .ok()
            .as_deref()
            .and_then(|t| field(t, "port"))
            == Some(&port.to_string())
        {
            let _ = std::fs::remove_file(&live_file);
        }
        if let Some(dir) = registry_dir() {
            let _ = std::fs::remove_file(dir.join(port.to_string()));
        }
    };
    if all {
        let entries = registry_dir().and_then(|d| std::fs::read_dir(d).ok());
        let mut found: Vec<(u16, u32, std::path::PathBuf)> = entries
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let port = e.file_name().to_str()?.parse().ok()?;
                let text = std::fs::read_to_string(e.path()).ok()?;
                Some((
                    port,
                    field(&text, "pid")?.parse().ok()?,
                    field(&text, "tf")?.into(),
                ))
            })
            .collect();
        found.sort();
        for (port, pid, tf_md) in found {
            report(&tf_md, port, pid);
        }
    } else {
        let cwd = std::env::current_dir().map_err(|e| format!("tf live: {e}"))?;
        let path = tfmd::find_tf_md(&cwd).map_err(|e| format!("tf live: {e}"))?;
        let record = std::fs::read_to_string(path.with_file_name(".live")).ok();
        let port = record
            .as_deref()
            .and_then(|t| field(t, "port")?.parse().ok());
        let pid = record
            .as_deref()
            .and_then(|t| field(t, "pid")?.parse().ok());
        match (port, pid) {
            (Some(port), Some(pid)) => report(&path, port, pid),
            _ => println!("tf live: no live of this project is running"),
        }
    }
    if all {
        println!("tf live: {stopped} stopped");
    }
    match failed.is_empty() {
        true => Ok(()),
        false => Err(failed.join("\n")),
    }
}

/// Starts the server; Ok(false) when a live of this project already runs: nothing is started.
fn start(opts: Opts) -> Result<bool, String> {
    let cwd = std::env::current_dir().map_err(|e| format!("tf live: {e}"))?;
    let path = tfmd::find_tf_md(&cwd).map_err(|e| format!("tf live: {e}"))?;
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
    let title = tab_title(&path, home.as_deref());
    let live_file = path.with_file_name(".live");
    // one live per project: the agent runs `tf live` every time it needs the view
    let running = std::fs::read_to_string(&live_file)
        .ok()
        .and_then(|t| {
            t.lines()
                .find_map(|l| l.strip_prefix("port=")?.trim().parse().ok())
        })
        .filter(|&p| running_on(p, &title));
    if let Some(p) = running {
        eprintln!("tf live: http://127.0.0.1:{p}/ is running already");
        return Ok(false);
    }
    let (git_ref, source) = make_source(&path, opts.git_ref)?;
    let listener = match opts.port {
        Some(port) => TcpListener::bind(("127.0.0.1", port))
            .map_err(|e| format!("tf live: cannot listen on 127.0.0.1:{port}: {e}"))?,
        // the default port may be a live of another project: any free port then
        None => TcpListener::bind(("127.0.0.1", DEFAULT_PORT))
            .or_else(|_| TcpListener::bind(("127.0.0.1", 0)))
            .map_err(|e| format!("tf live: cannot listen on 127.0.0.1: {e}"))?,
    };
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    serve(listener, source, POLL, page(&title)).map_err(|e| e.to_string())?;
    std::fs::write(
        &live_file,
        format!("port={port}\npid={}\n", std::process::id()),
    )
    .map_err(|e| format!("tf live: {}: {e}", live_file.display()))?;
    if let Some(dir) = registry_dir() {
        let entry = format!("pid={}\ntf={}\n", std::process::id(), path.display());
        if std::fs::create_dir_all(&dir)
            .and_then(|_| std::fs::write(dir.join(port.to_string()), entry))
            .is_err()
        {
            eprintln!(
                "tf live: cannot register in {}, `stop --all` will not see it",
                dir.display()
            );
        }
    }
    let url = format!("http://127.0.0.1:{port}/");
    match &git_ref {
        Some(r) => eprintln!(
            "tf live: {url} reads {} from the disk, merged is against {r}",
            path.display()
        ),
        None => eprintln!("tf live: {url} reads {} from the disk", path.display()),
    }
    if !opts.no_open {
        open_browser(&url);
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOC: &str = "## ✅ first \"one\"\n`1` `t`\\\n`>2`\n\n## ⬜ second\n`2`\\\n`<1` `>99`\n\n## ✅ lone\n`3`\n\n## ⬜ small\n`4`\\\n`>5`\n\n## ⬜ end\n`5`\n\n## ✅ big a\n`6`\\\n`>7`\n\n## ⬜ big b\n`7`\\\n`>8`\n\n## ⬜ big c\n`8`\n";

    fn ids(json: &str) -> Vec<u64> {
        json.split("\"id\":")
            .skip(1)
            .map(|r| r.split(',').next().unwrap().parse().unwrap())
            .collect()
    }

    #[test]
    fn json_escapes_and_keeps_known_edges() {
        let doc = Document::parse(DOC);
        let json = graph_json(&doc, None, &[], false, true);
        assert!(json.contains("{\"id\":1,\"title\":\"first \\\"one\\\"\",\"state\":\"done\",\"tags\":[\"t\"],\"size\":2,\"body\":\"\",\"notes\":[],\"merge\":\"merged\",\"blocked\":false}"));
        assert!(
            json.ends_with("\"edges\":[[1,2],[4,5],[6,7],[7,8]],\"sessions\":[],\"history\":[],\"listening\":false}")
        );
    }

    #[test]
    fn json_has_the_body_and_the_notes() {
        let doc = Document::parse("## ⬜ a\n`1`\n\nSome *words*.\n\n<details><summary>A</summary>\n\nA: noted\n\n</details>\n");
        let json = graph_json(&doc, None, &[], false, true);
        assert!(json.contains("\"body\":\"Some *words*.\",\"notes\":[{\"k\":\"A\",\"text\":\"noted\"}],\"merge\":\"open\""), "{json}");
    }

    #[test]
    fn trees_come_biggest_first_and_closed_loners_only_with_all() {
        let doc = Document::parse(DOC);
        assert_eq!(
            ids(&graph_json(&doc, None, &[], false, false)),
            [6, 7, 8, 1, 2, 4, 5]
        );
        assert_eq!(
            ids(&graph_json(&doc, None, &[], false, true)),
            [6, 7, 8, 1, 2, 4, 5, 3]
        );
        assert_eq!(
            graph_json(&doc, None, &[], false, false),
            graph_json(&Document::parse(DOC), None, &[], false, false)
        );
    }

    fn merges(json: &str) -> Vec<(u64, String, bool)> {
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
                (id, m, n.contains("\"blocked\":true"))
            })
            .collect()
    }

    #[test]
    fn merge_is_against_the_ref_and_unmerged_keeps_the_blocked_blocked() {
        let base = Document::parse("## ✅ a\n`1`\\\n`>2`\n\n## ⬜ b\n`2`\n\n## ⬜ c\n`3`\\\n`>4`\n\n## ⬜ d\n`4`\n\n## ⬜ e\n`5`\n");
        let disk = Document::parse("## ✅ a\n`1`\\\n`>2`\n\n## ⬜ b\n`2`\n\n## ✅ c\n`3`\\\n`>4`\n\n## ⬜ d\n`4`\n\n## ⬜ e renamed\n`5`\n\n## ⬜ f\n`6`\n");
        let m: HashMap<u64, (String, bool)> =
            merges(&graph_json(&disk, Some(&base), &[], false, true))
                .into_iter()
                .map(|(i, m, b)| (i, (m, b)))
                .collect();
        assert_eq!(m[&1], ("merged".into(), false));
        assert_eq!(m[&3], ("unmerged".into(), false));
        assert_eq!(m[&4], ("open".into(), true)); // its blocker is closed on disk but not merged
        assert_eq!(m[&2], ("open".into(), false));
        assert_eq!(m[&5].0, "changed");
        assert_eq!(m[&6].0, "new");
        // without a ref every closed task is merged, and the closed blocker does not block
        let m: HashMap<u64, (String, bool)> = merges(&graph_json(&disk, None, &[], false, true))
            .into_iter()
            .map(|(i, m, b)| (i, (m, b)))
            .collect();
        assert_eq!(m[&3], ("merged".into(), false));
        assert_eq!(m[&4], ("open".into(), false));
    }

    #[test]
    fn an_unmerged_task_keeps_its_tree_in_the_open_picture() {
        let base = Document::parse("## ⬜ a\n`1`\n");
        let disk = Document::parse("## ✅ a\n`1`\n");
        assert_eq!(
            ids(&graph_json(&disk, None, &[], false, false)),
            Vec::<u64>::new()
        );
        assert_eq!(ids(&graph_json(&disk, Some(&base), &[], false, false)), [1]);
    }

    #[test]
    fn a_session_unblocks_what_it_plans_and_stays_out_of_the_rest() {
        let base = Document::parse("## ⬜ a\n`1`\\\n`>2` `>3`\n\n## ⬜ b\n`2`\n\n## ⬜ c\n`3`\n");
        let disk = Document::parse("## ✅ a\n`1`\\\n`>2` `>3`\n\n## ⬜ b\n`2`\n\n## ⬜ c\n`3`\n");
        let s = Session {
            id: 2,
            tasks: vec![(2, Status::Working), (7, Status::Pending)],
            at: 5,
            ended: None,
        };
        let json = graph_json(&disk, Some(&base), std::slice::from_ref(&s), false, true);
        let m: HashMap<u64, (String, bool)> = merges(&json)
            .into_iter()
            .map(|(i, m, b)| (i, (m, b)))
            .collect();
        assert_eq!(m[&1].0, "unmerged");
        assert!(!m[&2].1, "planned: the unmerged blocker does not block it");
        assert!(m[&3].1, "not planned: it stays blocked");
        // the unknown task 7 is left out of the sessions the page gets
        assert!(json.ends_with("\"sessions\":[{\"id\":2,\"at\":5,\"tasks\":[{\"id\":2,\"status\":\"working\"}]}],\"history\":[],\"listening\":true}"), "{json}");
    }

    fn call(port: u16, method: &str, path: &str, body: &str) -> String {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(
            s,
            "{method} {path} HTTP/1.1\r\nHost: x\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).unwrap();
        out
    }

    #[test]
    fn sessions_start_update_and_end_through_the_server() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        serve(
            listener,
            || {
                Ok(Loaded {
                    doc: Document::parse(DOC),
                    base: Ok(None),
                })
            },
            Duration::from_millis(20),
            live_assets::INDEX_HTML.to_vec(),
        )
        .unwrap();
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
        assert!(sessions(port).contains(
            "\"tasks\":[{\"id\":2,\"status\":\"pending\"},{\"id\":4,\"status\":\"pending\"}]"
        ));
        assert!(call(port, "POST", "/session/2/update", "4 working").starts_with("HTTP/1.1 200"));
        assert!(call(port, "POST", "/session/2/update", "add 5").starts_with("HTTP/1.1 200"));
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
        assert!(call(port, "DELETE", "/session/2", "").starts_with("HTTP/1.1 200"));
        assert!(call(port, "DELETE", "/session/2", "").starts_with("HTTP/1.1 404"));
        let ended = sessions(port);
        assert!(
            ended.starts_with("[],\"history\":[{\"id\":2,\"at\":"),
            "{ended}"
        );
        assert!(ended.contains(",\"ended\":"));
        assert!(
            call(port, "POST", "/session/2/update", "4 done").starts_with("HTTP/1.1 404"),
            "ended is not running"
        );
        // the same goal starts again: it runs, and its old entry leaves the history
        assert!(call(port, "POST", "/session", "2").ends_with("\r\n\r\n2"));
        assert!(sessions(port).ends_with("\"history\":[],\"listening\":true}"));
    }

    #[test]
    fn picks_go_through_the_server_and_a_session_clears_them() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        serve(
            listener,
            || {
                Ok(Loaded {
                    doc: Document::parse(DOC),
                    base: Ok(None),
                })
            },
            Duration::from_millis(20),
            live_assets::INDEX_HTML.to_vec(),
        )
        .unwrap();
        assert!(call(port, "GET", "/pick", "").ends_with("\r\n\r\n"));
        assert!(call(port, "POST", "/pick", "x").starts_with("HTTP/1.1 400"));
        assert!(call(port, "POST", "/pick", "4 99 2").starts_with("HTTP/1.1 200"));
        assert!(call(port, "GET", "/pick", "").ends_with("\r\n\r\n4\n2\n"));
        assert!(call(port, "POST", "/pick", "").starts_with("HTTP/1.1 200"));
        assert!(call(port, "GET", "/pick", "").ends_with("\r\n\r\n"));
        call(port, "POST", "/pick", "4");
        assert!(call(port, "POST", "/session", "2").ends_with("\r\n\r\n2"));
        assert!(call(port, "GET", "/pick", "").ends_with("\r\n\r\n"));
        call(port, "POST", "/pick", "4");
        call(port, "DELETE", "/session/2", "");
        assert!(call(port, "GET", "/pick", "").ends_with("\r\n\r\n"));
    }

    #[test]
    fn plays_queue_up_for_a_running_session_and_are_taken_in_order() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        serve(
            listener,
            || {
                Ok(Loaded {
                    doc: Document::parse(DOC),
                    base: Ok(None),
                })
            },
            Duration::from_millis(20),
            live_assets::INDEX_HTML.to_vec(),
        )
        .unwrap();
        // nothing runs: a play is refused
        assert!(call(port, "POST", "/play", "2").starts_with("HTTP/1.1 409"));
        assert!(call(port, "POST", "/session", "2").ends_with("\r\n\r\n2"));
        assert!(call(port, "POST", "/play", "x").starts_with("HTTP/1.1 400"));
        assert!(call(port, "POST", "/play", "99").starts_with("HTTP/1.1 400"));
        assert!(call(port, "POST", "/play", "4 99 2").starts_with("HTTP/1.1 200"));
        assert!(call(port, "POST", "/play", "5").starts_with("HTTP/1.1 200"));
        // one click is one entry, the clicks go in order
        assert!(call(port, "GET", "/play", "").ends_with("\r\n\r\n4 2\n"));
        assert!(call(port, "GET", "/play?wait=1", "").ends_with("\r\n\r\n5\n"));
        assert!(call(port, "GET", "/play?wait=1", "").starts_with("HTTP/1.1 204"));
        // a play that arrives during the wait ends it
        let waiter = std::thread::spawn(move || call(port, "GET", "/play?wait=20", ""));
        std::thread::sleep(Duration::from_millis(200));
        call(port, "POST", "/play", "2");
        assert!(waiter.join().unwrap().ends_with("\r\n\r\n2\n"));
        call(port, "POST", "/play", "2");
        call(port, "DELETE", "/session/2", "");
        assert!(call(port, "GET", "/play", "").starts_with("HTTP/1.1 204"));
    }

    #[test]
    fn the_tab_is_named_after_the_project() {
        let home = Path::new("/home/me");
        let t = |p: &str| tab_title(Path::new(p), Some(home));
        assert_eq!(t("/home/me/dev/tf/.tf/tf.md"), "tf ~/dev/tf");
        assert_eq!(t("/home/me/.tf/tf.md"), "tf ~");
        assert_eq!(t("/srv/x/.tf/tf.md"), "tf /srv/x");
        assert_eq!(tab_title(Path::new("/srv/x/.tf/tf.md"), None), "tf /srv/x");
        let html = String::from_utf8(page("tf ~/a<b>")).unwrap();
        assert!(html.contains("<title>tf ~/a&lt;b&gt;</title>"), "{html}");
        assert!(!html.contains("<title>tf live</title>"));
    }

    #[test]
    fn a_waiting_agent_is_listening_and_takes_a_play_without_a_session() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        serve(
            listener,
            || {
                Ok(Loaded {
                    doc: Document::parse(DOC),
                    base: Ok(None),
                })
            },
            Duration::from_millis(20),
            page("tf ~/x"),
        )
        .unwrap();
        assert!(running_on(port, "tf ~/x"));
        assert!(!running_on(port, "tf ~/y"));
        let listening = |v: &str| call(port, "GET", "/graph", "").contains(v);
        assert!(listening("\"listening\":false}"));
        assert!(call(port, "POST", "/play", "2").starts_with("HTTP/1.1 409"));
        let waiter = std::thread::spawn(move || call(port, "GET", "/play?wait=20", ""));
        std::thread::sleep(Duration::from_millis(300));
        assert!(listening("\"listening\":true}"));
        assert!(call(port, "POST", "/play", "2").starts_with("HTTP/1.1 200"));
        assert!(waiter.join().unwrap().ends_with("\r\n\r\n2\n"));
        std::thread::sleep(Duration::from_millis(100));
        assert!(listening("\"listening\":false}"));
    }

    #[test]
    fn the_history_is_newest_first_and_capped() {
        let mut st = State::new(Loaded {
            doc: Document::parse(DOC),
            base: Ok(None),
        });
        st.sessions.clear();
        for i in 0..(HISTORY as u64 + 3) {
            st.sessions.push(Session {
                id: 100 + i,
                tasks: vec![(2, Status::Done)],
                at: 1,
                ended: None,
            });
        }
        for i in 0..(HISTORY as u64 + 3) {
            st.sessions[i as usize].ended = Some(10 + i);
        }
        // one more ending trims the oldest
        st.sessions.push(Session {
            id: 2,
            tasks: vec![(2, Status::Working)],
            at: 1,
            ended: None,
        });
        st.end(2).unwrap();
        let ended: Vec<u64> = st
            .sessions
            .iter()
            .filter(|s| s.ended.is_some())
            .map(|s| s.id)
            .collect();
        assert_eq!(ended.len(), HISTORY);
        assert!(!ended.contains(&100), "the oldest went out");
        let json = graph_json(&st.loaded.doc, None, &st.sessions, false, true);
        let h = json.split("\"history\":").nth(1).unwrap();
        assert!(h.starts_with("[{\"id\":2,"), "newest first: {h}");
    }

    #[test]
    fn args() {
        let a = |v: &[&str]| parse_args(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(a(&[]), Ok(Opts::default()));
        let o = a(&["--port", "0", "--ref=main", "--no-open"]).unwrap();
        assert_eq!(
            (o.port, o.git_ref.as_deref(), o.no_open),
            (Some(0), Some("main"), true)
        );
        assert!(a(&["--port", "x"]).is_err() && a(&["--ref"]).is_err() && a(&["go"]).is_err());
        let o = a(&["stop"]).unwrap();
        assert!(o.stop && !o.all);
        let o = a(&["stop", "--all"]).unwrap();
        assert!(o.stop && o.all);
        assert!(a(&["stop", "--now"]).is_err() && a(&["stop", "--all", "x"]).is_err());
    }

    #[test]
    fn a_record_is_read_by_key_and_a_stale_one_kills_nothing() {
        assert_eq!(field("port=7\npid=9\n", "pid"), Some("9"));
        assert_eq!(field("port=7\n", "pid"), None);
        // nothing answers on a free port: stale, Ok(false), no kill
        let port = TcpListener::bind(("127.0.0.1", 0))
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        assert_eq!(stop_server(port, std::process::id(), "tf ~/x"), Ok(false));
    }

    fn get(port: u16, path: &str) -> String {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(s, "GET {path} HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
        let mut out = Vec::new();
        s.read_to_end(&mut out).unwrap();
        String::from_utf8_lossy(&out).into_owned()
    }

    #[test]
    fn serves_the_ui_and_the_graph_and_pushes_changes() {
        let text = Arc::new(Mutex::new(DOC.to_string()));
        let t = Arc::clone(&text);
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        serve(
            listener,
            move || {
                Ok(Loaded {
                    doc: Document::parse(&t.lock().unwrap()),
                    base: Ok(None),
                })
            },
            Duration::from_millis(20),
            live_assets::INDEX_HTML.to_vec(),
        )
        .unwrap();

        assert!(get(port, "/").starts_with("HTTP/1.1 200 OK"));
        assert!(get(port, "/tf_live.js").contains("text/javascript"));
        assert!(get(port, "/tf_live_bg.wasm").contains("application/wasm"));
        assert!(get(port, "/nope").starts_with("HTTP/1.1 404"));
        assert!(get(port, "/graph").ends_with(&graph_json(
            &Document::parse(DOC),
            None,
            &[],
            false,
            false
        )));
        assert!(get(port, "/graph?all=1").ends_with(&graph_json(
            &Document::parse(DOC),
            None,
            &[],
            false,
            true
        )));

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
}
