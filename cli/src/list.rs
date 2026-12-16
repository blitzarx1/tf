//! Read-only queries over the nearest task file.
use crate::tfmd::{
    self,
    graph::{Dir, Graph},
    parser::{Document, Pic, Task},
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
  Default: open goals in file order with relative path and heading line.
  --state STATE    todo, question, draft, backlog, done, rip, job or all
  -b, --backlog    add backlog to the selected states
  --id ID          exact ID (defaults to all states)
  --project PATH   exact project chip, / for the home folder
  --tag TAG        require this tag
  --link ID        direct neighbor, '<ID' for a prerequisite, '>ID' for a dependent
  Repeat states, IDs or projects for alternatives, tags or links to require each.
  -r, --regex RE   match a Rust regular expression
  --scope SCOPE    header (default), text (title and description), all (including notes)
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
    ids: Vec<u64>,
    projects: Vec<&'a str>,
    tags: Vec<&'a str>,
    links: Vec<(Option<Dir>, u64)>,
    pattern: Option<Regex>,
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
                    if !matches!(
                        v,
                        "all" | "todo" | "question" | "draft" | "backlog" | "done" | "rip" | "job"
                    ) {
                        return Err(format!("unknown state {v}"));
                    }
                    q.states.push(v)
                }
                "--backlog" => q.backlog = true,
                "--id" => q.ids.push(number(value()?)?),
                "--tag" => q.tags.push(value()?),
                "--project" => q.projects.push(value()?),
                "--link" => {
                    let v = value()?;
                    q.links.push(if let Some(n) = v.strip_prefix('<') {
                        (Some(Dir::BlockedBy), number(n)?)
                    } else if let Some(n) = v.strip_prefix('>') {
                        (Some(Dir::Blocking), number(n)?)
                    } else {
                        (None, number(v)?)
                    });
                }
                "--regex" => q.pattern = Some(Regex::new(value()?).map_err(|e| e.to_string())?),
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
    if !q.scope.is_empty() && q.pattern.is_none() {
        return Err("--scope requires --regex".into());
    }
    Ok(q)
}

fn blockers(g: &Graph, id: u64) -> impl DoubleEndedIterator<Item = u64> + '_ {
    g.next(id, Dir::BlockedBy)
        .iter()
        .copied()
        .filter(|&b| g.pic(b).is_some_and(Pic::is_open))
}
impl Query<'_> {
    fn matches(&self, t: &Task, g: &Graph) -> bool {
        let (Some(id), Some(pic)) = (t.id, t.pic) else {
            return false;
        };
        if self.next {
            return pic.group() == 0;
        }
        let state = if self.states.is_empty() {
            !self.ids.is_empty() || pic.group() == 0
        } else {
            self.states.contains(&"all") || self.states.contains(&pic.name())
        };
        (state || self.backlog && pic == Pic::Backlog)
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
                [Dir::BlockedBy, Dir::Blocking]
                    .into_iter()
                    .any(|d| dir.is_none_or(|x| x == d) && g.next(id, d).contains(&n))
            })
            && self
                .ready
                .is_none_or(|ready| pic.is_open() && blockers(g, id).next().is_none() == ready)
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

fn relative(cwd: &Path, path: &Path) -> PathBuf {
    for (n, base) in cwd.ancestors().enumerate() {
        if let Ok(rest) = path.strip_prefix(base) {
            return PathBuf::from("../".repeat(n)).join(rest);
        }
    }
    path.to_owned()
}

fn render(doc: &Document, path: &Path, q: &Query) -> Result<String, String> {
    if !doc.diagnostics.is_empty() {
        return Err(doc
            .diagnostics
            .iter()
            .map(|d| format!("{}:{}: {}", path.display(), d.line, d.message))
            .collect::<Vec<_>>()
            .join("\n"));
    }
    let g = Graph::new(doc);
    let tasks: HashMap<_, _> = doc.tasks.iter().map(|t| (t.id.unwrap(), t)).collect();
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
    } else if q.sort == "id" {
        ids.sort_unstable()
    } else if q.sort == "weight" {
        ids.sort_by_key(|id| tasks[id].blocked_by.len())
    }
    let mut rows = vec![];
    for id in ids.into_iter().take(q.limit.unwrap_or(usize::MAX)) {
        let t = tasks[&id];
        rows.push(match q.output {
            Output::Id => id.to_string(),
            Output::Title => t.title.clone(),
            Output::Full => t.lines.join("\n"),
            Output::Header => {
                let mut chips = t.tags.clone();
                chips.extend(t.projects.iter().cloned());
                let pic = t.pic.unwrap();
                if (q.sort == "graph" || q.ready.is_some()) && pic.is_open() {
                    let pending = blockers(&g, id).map(|b| b.to_string()).collect::<Vec<_>>();
                    chips.push(if pending.is_empty() {
                        "ready".into()
                    } else {
                        format!("blocked by {}", pending.join(","))
                    });
                }
                let meta = if chips.is_empty() {
                    String::new()
                } else {
                    format!(" [{}]", chips.join(" "))
                };
                format!(
                    "{}:{}: {} {id}{meta} {}",
                    path.display(),
                    t.line,
                    pic.glyph(),
                    t.title
                )
            }
        });
    }
    Ok(rows.join(if q.output == Output::Full {
        "\n\n"
    } else {
        "\n"
    }))
}

pub fn run(args: &[String]) -> ExitCode {
    let q = match parse(args) {
        Ok(q) => q,
        Err(e) => {
            eprintln!("tf list: {e}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let result = tfmd::load("list").and_then(|(path, doc)| {
        let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
        render(&doc, &relative(&cwd, &path), &q)
    });
    match result {
        Ok(s) => {
            if !s.is_empty() {
                println!("{s}")
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("tf list: {e}");
            ExitCode::FAILURE
        }
    }
}
