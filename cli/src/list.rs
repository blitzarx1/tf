//! Read-only queries over the nearest task file, or over the files of other registered `.tf`
//! (`--all`, `--root`): the index of `$HOME/.tf` names them (`index`). The links are followed into
//! the other registered files, whichever file is listed: a blocker there counts.
use crate::index;
use crate::tfmd::{
    self,
    graph::{Dir, Graph},
    parser::{Document, Kind, Pic, Priority, Task},
    Others, World,
};
use regex::Regex;
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    process::ExitCode,
};

pub const USAGE: &str =
    "usage: tf list [filters] [--sort file|id|weight|graph] [--limit N] [-i|-t|--full]
       tf list --next [-i|-t|--full]
  Default: open goals of the nearest .tf in file order, with relative path and heading line.
  --all            the tasks of every registered .tf, in the order of `tf roots`
  --root PATH      the tasks of the registered .tf with that home folder (a line of `tf roots`)
  --state STATE    todo, draft, backlog, done, rip or all
  --type TYPE      task, bug, question or job; a job is listed only with `--type job`,
                   `--state all` or --id
  --priority LEVEL high, medium or low; a task with none set counts as medium
  -b, --backlog    add backlog to the selected states
  --id ID          exact ID (defaults to all states)
  --project PATH   exact project chip, / for the home folder
  --tag TAG        require this tag
  --link ID        direct neighbor, '<ID' for a prerequisite, '>ID' for a dependent,
                   '^ID' for a task that came from ID (`caused by`)
                   (a link may name a task of another registered .tf: its state counts for
                   --ready, --blocked and --sort graph, and --next may return it, with its file)
  Repeat states, types, priorities, IDs, projects or roots for alternatives, tags or links to require each.
  With --all or --root the rows of a file follow those of the file before it, each row starts
  with the absolute path of its tf.md, the other filters and --sort work inside each file, and
  --limit counts the whole output; --next takes one file (no --all, one --root at most).
  -r, --regex RE   match a Rust regular expression
  --scope SCOPE    header (default), text (title and description), all (including notes)
  --search TEXT    find tasks as the live page does: the letters of each word in order inside one
                   word (fuzzy: `srch` finds `search`), all the words in one sentence of the title
                   or of the description, or a piece of the id; the closest title first, then the
                   closest description (no --regex, no --sort)
  --ready          open tasks without open blockers
  --blocked        open tasks with open blockers
  --sort graph     prerequisites first, with readiness and blocker IDs
  --sort weight    fewest written < chips first
  --limit N        at most N rows
  --next           first work item of the first goal, including backlog prerequisites
  -i, --id-only    bare IDs
  -t, --title-only bare titles
  --full           entire Markdown entries";

#[derive(Default, PartialEq)]
enum Output {
    #[default]
    Header,
    Id,
    Title,
    Full,
}
#[derive(Default)]
struct Query<'a> {
    states: Vec<&'a str>,
    kinds: Vec<Kind>,
    levels: Vec<Priority>,
    ids: Vec<u64>,
    projects: Vec<&'a str>,
    /// `--all`: every registered `.tf`.
    all: bool,
    /// `--root`: the home folders of the `.tf` to read.
    roots: Vec<&'a str>,
    tags: Vec<&'a str>,
    links: Vec<(Option<Dir>, u64)>,
    pattern: Option<Regex>,
    search: Option<&'a str>,
    scope: &'a str,
    sort: &'a str,
    ready: Option<bool>,
    next: bool,
    backlog: bool,
    limit: Option<usize>,
    output: Output,
}

fn number(s: &str) -> Result<u64, String> {
    s.parse().map_err(|_| format!("invalid ID {s}"))
}

fn parse(args: &[String]) -> Result<Query<'_>, String> {
    let mut q = Query::default();
    let mut it = args.iter().map(String::as_str);
    let mut selection = false;
    while let Some(arg) = it.next() {
        let mut flags = Vec::new();
        if arg.starts_with('-') && !arg.starts_with("--") && arg.len() > 1 {
            for c in arg[1..].chars() {
                flags.push(match c {
                    'b' => "--backlog",
                    't' => "--title-only",
                    'i' => "--id-only",
                    'r' => "--regex",
                    _ => return Err(format!("unknown flag -{c}")),
                });
            }
        } else {
            flags.push(arg);
        }
        for flag in flags {
            let mut value = || {
                it.next()
                    .filter(|v| !v.is_empty() && !v.starts_with('-'))
                    .ok_or_else(|| format!("missing value for {flag}"))
            };
            match flag {
                "--next" => {
                    q.next = true;
                    continue;
                }
                "--full" | "--id-only" | "--title-only" => {
                    if q.output != Output::Header {
                        return Err("choose one output mode".into());
                    }
                    q.output = match flag {
                        "--full" => Output::Full,
                        "--id-only" => Output::Id,
                        _ => Output::Title,
                    };
                    continue;
                }
                "--state" => {
                    let v = value()?;
                    if !matches!(v, "all" | "todo" | "draft" | "backlog" | "done" | "rip") {
                        return Err(format!("unknown state {v}"));
                    }
                    q.states.push(v)
                }
                "--type" => {
                    let v = value()?;
                    q.kinds
                        .push(Kind::named(v).ok_or_else(|| format!("unknown type {v}"))?)
                }
                "--priority" => {
                    let v = value()?;
                    q.levels
                        .push(Priority::named(v).ok_or_else(|| format!("unknown priority {v}"))?)
                }
                "--backlog" => q.backlog = true,
                // which files are read is no selection of tasks: `--next` takes one of them
                "--all" => {
                    q.all = true;
                    continue;
                }
                "--root" => {
                    q.roots.push(value()?);
                    continue;
                }
                "--id" => q.ids.push(number(value()?)?),
                "--tag" => q.tags.push(value()?),
                "--project" => q.projects.push(value()?),
                "--link" => {
                    let v = value()?;
                    q.links.push(if let Some(n) = v.strip_prefix('<') {
                        (Some(Dir::BlockedBy), number(n)?)
                    } else if let Some(n) = v.strip_prefix('>') {
                        (Some(Dir::Blocking), number(n)?)
                    } else if let Some(n) = v.strip_prefix('^') {
                        (Some(Dir::CausedBy), number(n)?)
                    } else {
                        (None, number(v)?)
                    });
                }
                "--regex" => q.pattern = Some(Regex::new(value()?).map_err(|e| e.to_string())?),
                "--search" => q.search = Some(value()?),
                "--scope" => {
                    q.scope = value()?;
                    if !matches!(q.scope, "header" | "text" | "all") {
                        return Err("invalid scope".into());
                    }
                }
                "--sort" => {
                    q.sort = value()?;
                    if !matches!(q.sort, "file" | "id" | "weight" | "graph") {
                        return Err("invalid sort".into());
                    }
                }
                "--limit" => q.limit = Some(value()?.parse().map_err(|_| "invalid limit")?),
                "--ready" | "--blocked" => {
                    if q.ready.is_some() {
                        return Err("choose either --ready or --blocked".into());
                    }
                    q.ready = Some(flag == "--ready")
                }
                _ => return Err(format!("unknown argument {flag}")),
            }
            selection = true;
        }
    }
    if q.next && selection {
        return Err("--next accepts only output modifiers".into());
    }
    if q.all && !q.roots.is_empty() {
        return Err("choose either --all or --root".into());
    }
    if q.next && (q.all || q.roots.len() > 1) {
        return Err("--next reads one file: no --all, one --root at most".into());
    }
    if q.search.is_some() && (q.pattern.is_some() || !q.sort.is_empty()) {
        return Err("--search goes with no --regex and no --sort: it has its own order".into());
    }
    if !q.scope.is_empty() && q.pattern.is_none() {
        return Err("--scope requires --regex".into());
    }
    Ok(q)
}

fn blockers(g: &Graph, id: u64) -> impl DoubleEndedIterator<Item = u64> + '_ {
    g.next(id, Dir::BlockedBy)
        .iter()
        .copied()
        .filter(|&b| g.is_open(b))
}
impl Query<'_> {
    /// How the task matches `--search`.
    fn found(&self, t: &Task) -> Option<tf_search::Match> {
        let id = t.id?.to_string();
        tf_search::task(self.search?, &id, &t.title, &t.description())
    }

    fn matches(&self, t: &Task, g: &Graph) -> bool {
        let (Some(id), Some(pic)) = (t.id, t.pic) else {
            return false;
        };
        if self.next {
            return t.group() == 0;
        }
        let all = self.states.contains(&"all");
        let state = if self.states.is_empty() {
            !self.ids.is_empty() || pic.group() == 0
        } else {
            all || self.states.contains(&pic.name())
        };
        // the status of a job says nothing: it is given only when asked for
        let job =
            t.kind != Kind::Job || all || !self.ids.is_empty() || self.kinds.contains(&Kind::Job);
        (state || self.backlog && pic == Pic::Backlog)
            && job
            && (self.kinds.is_empty() || self.kinds.contains(&t.kind))
            && (self.levels.is_empty() || self.levels.contains(&t.level()))
            && (self.ids.is_empty() || self.ids.contains(&id))
            && (self.projects.is_empty()
                || self.projects.iter().any(|&p| {
                    if p == "/" {
                        t.projects.is_empty()
                    } else {
                        t.projects.iter().any(|v| v == p)
                    }
                }))
            && self.tags.iter().all(|&tag| t.tags.iter().any(|v| v == tag))
            && self.links.iter().all(|&(dir, n)| {
                [Dir::BlockedBy, Dir::Blocking, Dir::CausedBy, Dir::Causes]
                    .into_iter()
                    .any(|d| dir.is_none_or(|x| x == d) && g.next(id, d).contains(&n))
            })
            && self
                .ready
                .is_none_or(|ready| t.is_open() && blockers(g, id).next().is_none() == ready)
            && (self.search.is_none() || self.found(t).is_some())
            && self.pattern.as_ref().is_none_or(|r| match self.scope {
                "text" => r.is_match(&t.title) || r.is_match(&t.description()),
                "all" => r.is_match(&t.lines.join("\n")),
                _ => r.is_match(&t.header().join("\n")),
            })
    }
}

// Walk through hidden prerequisites too. Only project onto visible rows after ordering.
fn order(g: &Graph, roots: &[u64]) -> Result<Vec<u64>, String> {
    let mut active = HashSet::new();
    let mut done = HashSet::new();
    let mut out = vec![];
    for &root in roots {
        let mut stack = vec![(root, false)];
        while let Some((id, exit)) = stack.pop() {
            if exit {
                active.remove(&id);
                done.insert(id);
                out.push(id)
            } else if !done.contains(&id) {
                if !active.insert(id) {
                    return Err(format!("cycle at task {id}"));
                }
                stack.push((id, true));
                stack.extend(blockers(g, id).rev().map(|b| (b, false)));
            }
        }
    }
    Ok(out)
}

pub fn relative(cwd: &Path, path: &Path) -> PathBuf {
    for (n, base) in cwd.ancestors().enumerate() {
        if let Ok(rest) = path.strip_prefix(base) {
            return PathBuf::from("../".repeat(n)).join(rest);
        }
    }
    path.to_owned()
}

/// The row of a task: where it is, its status, its id, its type, priority, tags and projects, its title.
/// `extra` is one more word among the chips.
pub fn header(path: &Path, t: &Task, extra: Option<String>) -> String {
    let mut chips: Vec<String> = t.kind.chip().into_iter().collect();
    chips.extend(t.priority.map(Priority::chip));
    chips.extend(t.tags.iter().cloned());
    chips.extend(t.projects.iter().cloned());
    chips.extend(extra);
    let meta = if chips.is_empty() {
        String::new()
    } else {
        format!(" [{}]", chips.join(" "))
    };
    let mark = t.pic.map_or("", |p| p.mark());
    let id = t.id.unwrap_or_default();
    format!(
        "{}:{}: {mark} {id}{meta} {}",
        path.display(),
        t.line,
        t.title
    )
}

/// The rows of one file, `limit` at most. The graph is the one of the file and of `others`, the
/// tasks of the other registered files: a row is a task of the file, except the one of `--next`,
/// which may be a prerequisite in another file and then names that file.
fn render(
    doc: &Document,
    path: &Path,
    q: &Query,
    limit: usize,
    others: &Others,
) -> Result<Vec<String>, String> {
    if !doc.diagnostics.is_empty() {
        return Err(doc
            .diagnostics
            .iter()
            .map(|d| format!("{}:{}: {}", path.display(), d.line, d.message))
            .collect::<Vec<_>>()
            .join("\n"));
    }
    let all = others.with(doc);
    let g = Graph::new(&all);
    let tasks: HashMap<_, _> = all.tasks.iter().map(|t| (t.id.unwrap(), t)).collect();
    let mut ids: Vec<_> = doc
        .tasks
        .iter()
        .filter(|t| q.matches(t, &g))
        .map(|t| t.id.unwrap())
        .take(if q.next { 1 } else { usize::MAX })
        .collect();
    if q.next || q.sort == "graph" {
        let mut ordered = order(&g, &ids)?;
        if q.next {
            ordered.truncate(1)
        } else {
            let visible: HashSet<_> = ids.into_iter().collect();
            ordered.retain(|id| visible.contains(id));
        }
        ids = ordered;
    } else if q.search.is_some() {
        ids.sort_by_key(|id| q.found(tasks[id]))
    } else if q.sort == "id" {
        ids.sort_unstable()
    } else if q.sort == "weight" {
        ids.sort_by_key(|id| tasks[id].blocked_by.len())
    }
    let mut rows = vec![];
    for id in ids.into_iter().take(limit) {
        let t = tasks[&id];
        rows.push(match q.output {
            Output::Id => id.to_string(),
            Output::Title => t.title.clone(),
            Output::Full => t.lines.join("\n"),
            Output::Header => {
                let extra = ((q.sort == "graph" || q.ready.is_some()) && t.is_open()).then(|| {
                    let pending = blockers(&g, id).map(|b| b.to_string()).collect::<Vec<_>>();
                    if pending.is_empty() {
                        "ready".into()
                    } else {
                        format!("blocked by {}", pending.join(","))
                    }
                });
                header(
                    others.file.get(&id).map_or(path, PathBuf::as_path),
                    t,
                    extra,
                )
            }
        });
    }
    Ok(rows)
}

/// The files the query reads, each with the path its rows show: the nearest `tf.md`, relative to
/// the current folder, or the ones `--all` and `--root` name, absolute.
fn files(q: &Query) -> Result<Vec<(PathBuf, PathBuf)>, String> {
    let cwd = std::env::current_dir().map_err(|e| format!("tf list: {e}"))?;
    if !q.all && q.roots.is_empty() {
        let path = tfmd::find_tf_md(&cwd).map_err(|e| format!("tf list: {e}"))?;
        let shown = relative(&cwd, &path);
        return Ok(vec![(path, shown)]);
    }
    let home = index::home().ok_or("tf list: $HOME is not set")?;
    let registered = index::roots(&home, &index::read(&home));
    let roots = if q.all {
        registered
    } else {
        let mut roots = Vec::new();
        for r in &q.roots {
            let given = cwd.join(r);
            let root = std::fs::canonicalize(&given).unwrap_or(given);
            if !registered.contains(&root) {
                return Err(format!(
                    "tf list: {} is not the home folder of a registered .tf (see `tf roots`)",
                    root.display()
                ));
            }
            if !roots.contains(&root) {
                roots.push(root);
            }
        }
        roots
    };
    Ok(roots
        .iter()
        .map(|r| (index::tf_md(r), index::tf_md(r)))
        .collect())
}

/// The rows of every file of the query, and the errors of the files that could not be listed: a
/// broken file of another project does not hide the rows of the rest.
fn rows(q: &Query) -> Result<(Vec<String>, Vec<String>), String> {
    let files = files(q)?;
    let world = World::load("list");
    world.warn_duplicates("list");
    let (mut rows, mut errors) = (Vec::new(), Vec::new());
    for (path, shown) in &files {
        let left = q.limit.map_or(usize::MAX, |l| l.saturating_sub(rows.len()));
        let listed = tfmd::load_path("list", path, None)
            .and_then(|doc| render(&doc, shown, q, left, &world.others(path, &doc)));
        match listed {
            Ok(r) => rows.extend(r),
            Err(e) if files.len() == 1 => return Err(e),
            Err(e) => errors.push(e),
        }
    }
    Ok((rows, errors))
}

pub fn run(args: &[String]) -> ExitCode {
    let q = match parse(args) {
        Ok(q) => q,
        Err(e) => {
            eprintln!("tf list: {e}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    // an error of the lookup or of a read names the command already, one of a file does not
    let say = |e: &str| match e.starts_with("tf list: ") {
        true => eprintln!("{e}"),
        false => eprintln!("tf list: {e}"),
    };
    match rows(&q) {
        Ok((rows, errors)) => {
            if !rows.is_empty() {
                let gap = if q.output == Output::Full {
                    "\n\n"
                } else {
                    "\n"
                };
                println!("{}", rows.join(gap))
            }
            errors.iter().for_each(|e| say(e));
            match errors.is_empty() {
                true => ExitCode::SUCCESS,
                false => ExitCode::FAILURE,
            }
        }
        Err(e) => {
            say(&e);
            ExitCode::FAILURE
        }
    }
}
