//! `tf new` and the state commands `tf todo|bug|backlog|done|rip`: the deterministic edits of `tf.md`.

use crate::tfmd::graph::{Dir, Graph};
use crate::tfmd::parser::{commit_of, is_session_id, Document, Pic, Task};
use crate::tfmd::wrap::{markdown, markdown_to, wrap_words, WIDTH};
use crate::tfmd::{self, Others};
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn check_tag(tag: &str) -> Result<(), String> {
    let bad = tag.is_empty()
        || tag.chars().all(|c| c.is_ascii_digit())
        || is_session_id(tag)
        || tag.starts_with(['#', '<', '>', '/', '@'])
        || tag.contains(|c: char| c.is_whitespace() || c == '`');
    if bad {
        Err(format!("`{tag}` is not a valid tag"))
    } else {
        Ok(())
    }
}

/// Index where a task of `group` is inserted: after the last task of a group <= `group`
/// (`top`: before the first task of a group >= `group`, so a closed task goes to the top).
fn insert_at(doc: &Document, group: u8, top: bool) -> usize {
    let g = |t: &Task| t.pic.map_or(0, Pic::group);
    if top {
        doc.tasks
            .iter()
            .position(|t| g(t) >= group)
            .unwrap_or(doc.tasks.len())
    } else {
        doc.tasks
            .iter()
            .rposition(|t| g(t) <= group)
            .map_or(0, |i| i + 1)
    }
}

/// What `tf new` writes besides the title.
#[derive(Debug, Clone)]
pub struct NewTask {
    pub tags: Vec<String>,
    pub desc: String,
    /// The tasks that block the new one (`<id` chips).
    pub after: Vec<u64>,
    /// The tasks the new one blocks (`>id` chips).
    pub before: Vec<u64>,
    pub pic: Pic,
    /// Put it before the first task of its group (`--first`), not after the last one.
    pub first: bool,
}

impl Default for NewTask {
    fn default() -> Self {
        NewTask {
            tags: vec![],
            desc: String::new(),
            after: vec![],
            before: vec![],
            pic: Pic::Todo,
            first: false,
        }
    }
}

/// The links must name tasks of the file or of another registered one (`others`) and must not
/// make a cycle: the new task is blocked by `after` and blocks `before`, so a cycle is an `after`
/// task that `before` already blocks.
fn check_links(doc: &Document, n: &NewTask, others: &Others) -> Result<(), String> {
    let all = others.with(doc);
    for id in n.after.iter().chain(&n.before) {
        if all.find(*id).is_none() {
            return Err(format!("no task with id {id}"));
        }
    }
    let g = Graph::new(&all);
    for b in &n.before {
        let (cone, _) = g.cone(*b, Dir::Blocking, |_| true);
        if let Some(a) = n.after.iter().find(|a| cone.contains(a)) {
            return Err(format!("the links make a cycle: {b} already leads to {a}"));
        }
    }
    Ok(())
}

/// The header lines of an open task: the id and the tags, the projects, the links. Every line but
/// the last ends with `\`.
fn header_lines(
    id: u64,
    tags: &[String],
    projects: &[String],
    after: &[u64],
    before: &[u64],
) -> Vec<String> {
    let chips = |v: &[String]| {
        let v: Vec<String> = v.iter().map(|c| format!("`{c}`")).collect();
        v.join(" ")
    };
    let mut first = vec![id.to_string()];
    first.extend(tags.iter().cloned());
    let mut header = vec![chips(&first)];
    if !projects.is_empty() {
        header.push(chips(projects));
    }
    let links: Vec<String> = after
        .iter()
        .map(|i| format!("<{i}"))
        .chain(before.iter().map(|i| format!(">{i}")))
        .collect();
    if !links.is_empty() {
        header.push(wrap_words("", "", &chips(&links)).join("\n"));
    }
    let last = header.len() - 1;
    for h in &mut header[..last] {
        h.push('\\');
    }
    header
}

/// Adds a new task to the group of its pic: after the last task of the group, as a queue, or
/// before the first one with `n.first`. Returns its id, which no task of the file or of another
/// registered one (`others`) has.
pub fn new_task(
    doc: &mut Document,
    title: &str,
    n: &NewTask,
    now: u64,
    others: &Others,
) -> Result<u64, String> {
    let title = title.trim();
    if title.is_empty() || title.contains('\n') {
        return Err("the title is one non-empty line".into());
    }
    if !matches!(
        n.pic,
        Pic::Draft | Pic::Todo | Pic::Bug | Pic::Question | Pic::Backlog
    ) {
        return Err("a new task is a draft, open, a bug, a question or in the backlog".into());
    }
    n.tags.iter().try_for_each(|t| check_tag(t))?;
    check_links(doc, n, others)?;
    let mut id = now;
    while doc.find(id).is_some() || others.file.contains_key(&id) {
        id += 1;
    }
    let header = header_lines(id, &n.tags, &[], &n.after, &n.before);
    let mut text = format!("## {} {title}\n{}", n.pic.mark(), header.join("\n"));
    let desc = markdown(&n.desc);
    if !desc.is_empty() {
        text.push_str("\n\n");
        text.push_str(&desc.join("\n"));
    }
    let mut diags = vec![];
    let task = Task::parse(0, text.lines().map(str::to_string).collect(), &mut diags);
    let at = insert_at(doc, n.pic.group(), n.first);
    doc.tasks.insert(at, task);
    Ok(id)
}

/// Adds a task of each title (`--batch`); the first title stands first among the new ones, at the
/// end of the group or, with `n.first`, at its start. Returns the ids in the order of the titles.
pub fn new_tasks(
    doc: &mut Document,
    titles: &[String],
    n: &NewTask,
    now: u64,
    others: &Others,
) -> Result<Vec<u64>, String> {
    // at the start of the group the last title is made first, so that the first one ends up first
    let mut order: Vec<&String> = titles.iter().collect();
    if n.first {
        order.reverse();
    }
    let mut ids = vec![];
    for title in order {
        ids.push(new_task(doc, title, n, now, others)?);
    }
    if n.first {
        ids.reverse();
    }
    Ok(ids)
}

/// Adds the field `letter` (`C` or `A`) with `text` to the fold of the task: the fold is made when
/// the task has none, and the letter goes into its `<summary>`. The text hangs at column 3.
pub fn add_note(task: &mut Task, letter: char, text: &str) {
    let mut note: Vec<String> = vec![];
    for (i, l) in text.trim().lines().enumerate() {
        let l = l.trim_end();
        note.push(match (i, l.is_empty()) {
            (0, _) => format!("{letter}: {l}"),
            (_, true) => String::new(),
            _ => format!("   {l}"),
        });
    }
    let mut lines = task.lines.clone();
    while lines.last().is_some_and(|l| l.trim().is_empty()) {
        lines.pop();
    }
    let close = lines.iter().rposition(|l| l.trim() == "</details>");
    match close {
        Some(at) if task.has_fold => {
            if let Some(open) = lines
                .iter()
                .position(|l| l.starts_with("<details><summary>"))
            {
                lines[open] =
                    lines[open].replacen("</summary>", &format!(" · {letter}</summary>"), 1);
            }
            let mut add = note;
            add.push(String::new());
            lines.splice(at..at, add);
        }
        _ => {
            lines.push(String::new());
            lines.push(format!("<details><summary>{letter}</summary>"));
            lines.push(String::new());
            lines.extend(note);
            lines.push(String::new());
            lines.push("</details>".into());
        }
    }
    let mut diags = vec![];
    *task = Task::parse(task.line, lines, &mut diags);
}

/// Prepares the draft `id`: writes the title and the description the agent made of the words of the
/// owner, and keeps those words in an `A:` note. `title` None keeps the one of the draft; `n` has
/// the tags and the links to add, the description (empty: the one of the draft stays) and the pic
/// the draft gets. What stays as it was is not in the note. The id, the tags,
/// the projects, the links, the notes and the place in the file stay. Changes `doc` only when all
/// is right.
pub fn prepare(
    doc: &mut Document,
    id: u64,
    title: Option<&str>,
    n: &NewTask,
    others: &Others,
) -> Result<(), String> {
    let title = title.map(str::trim);
    if title.is_some_and(|t| t.is_empty() || t.contains('\n')) {
        return Err("the title is one non-empty line".into());
    }
    let at = doc.find(id).ok_or_else(|| match others.file.get(&id) {
        Some(file) => format!(
            "task {id} is a task of {}: run the command from that project",
            file.display()
        ),
        None => format!("no task with id {id}"),
    })?;
    let old = &doc.tasks[at];
    if old.pic != Some(Pic::Draft) {
        return Err(format!(
            "task {id} is not a draft: only a draft is prepared"
        ));
    }
    n.tags.iter().try_for_each(|t| check_tag(t))?;
    check_links(doc, n, others)?;
    fn joined<T: Clone + PartialEq>(old: &[T], new: &[T]) -> Vec<T> {
        let mut out = old.to_vec();
        for x in new {
            if !out.contains(x) {
                out.push(x.clone());
            }
        }
        out
    }
    let header = header_lines(
        id,
        &joined(&old.tags, &n.tags),
        &old.projects,
        &joined(&old.blocked_by, &n.after),
        &joined(&old.blocking, &n.before),
    );
    let mut lines = vec![format!(
        "## {} {}",
        n.pic.mark(),
        title.unwrap_or(&old.title)
    )];
    lines.extend(header.iter().flat_map(|h| h.lines()).map(str::to_string));
    let body = &old.lines[old.header().len()..];
    let fold = body
        .iter()
        .position(|l| old.has_fold && l.starts_with("<details>"))
        .unwrap_or(body.len());
    let desc = markdown(&n.desc);
    let mut original: Vec<&str> = vec![];
    if title.is_some_and(|t| t != old.title) {
        original.push(&old.title);
    }
    let said = body[..fold].join("\n");
    if desc.is_empty() {
        lines.extend_from_slice(body);
    } else {
        lines.push(String::new());
        lines.extend(desc);
        if fold < body.len() {
            lines.push(String::new());
            lines.extend_from_slice(&body[fold..]);
        }
        // the lines as the owner wrote them, code blocks included
        original.push(said.trim());
    }
    original.retain(|o| !o.is_empty());
    let mut diags = vec![];
    let mut task = Task::parse(old.line, lines, &mut diags);
    if !original.is_empty() {
        let note = format!("Original wording: {}", original.join("\n\n"));
        // the note hangs at column 3
        add_note(&mut task, 'A', &markdown_to(WIDTH - 3, &note).join("\n"));
    }
    let mut work = doc.clone();
    work.tasks[at] = task;
    if Graph::new(&others.with(&work))
        .cone(id, Dir::Blocking, |_| true)
        .1
    {
        return Err(format!("the links make a cycle through {id}"));
    }
    *doc = work;
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Todo,
    /// An open task that is a bug.
    Bug,
    Backlog,
    Done,
    Rip,
}

impl State {
    fn pic(self) -> Pic {
        match self {
            State::Todo => Pic::Todo,
            State::Bug => Pic::Bug,
            State::Backlog => Pic::Backlog,
            State::Done => Pic::Done,
            State::Rip => Pic::Rip,
        }
    }
}

/// Who closes a task and with what: the id of the agent session and the commits of the work.
#[derive(Debug, Clone, Copy, Default)]
pub struct Closing<'a> {
    pub session: Option<&'a str>,
    pub commits: &'a [String],
}

/// Makes the last header line of the task the one of its close: the session as a bare UUID, then
/// the commits as `@<hash>`. The previous one goes; with neither the task has none. Every header
/// line but the last ends with `\`, which this keeps.
fn set_closing(task: &mut Task, session: Option<&str>, commits: Vec<String>) {
    let own = |l: &String| {
        let mut chips = l.split('`').skip(1).step_by(2).peekable();
        chips.peek().is_some() && chips.all(|c| is_session_id(c) || commit_of(c).is_some())
    };
    let header = task.header().len();
    for i in (1..header).rev().filter(|&i| i > 1) {
        if own(&task.lines[i]) {
            task.lines.remove(i);
        }
    }
    let last = task.header().len() - 1;
    let line = task.lines[last].trim_end_matches('\\').to_string();
    task.lines[last] = line;
    let chips = session.map(|s| format!("`{s}`")).into_iter();
    let chips: Vec<String> = chips
        .chain(commits.iter().map(|c| format!("`@{c}`")))
        .collect();
    if !chips.is_empty() {
        task.lines[last].push('\\');
        task.lines.insert(last + 1, chips.join(" "));
    }
    task.session = session.map(str::to_string);
    task.commits = commits;
}

fn set_heading(task: &mut Task, pic: Pic, by: Closing) {
    let title = task
        .title
        .trim_start_matches("~~")
        .trim_end_matches("~~")
        .to_string();
    let title = if pic == Pic::Rip {
        format!("~~{title}~~")
    } else {
        title
    };
    task.title = title.clone();
    task.pic = Some(pic);
    task.lines[0] = format!("## {} {title}", pic.mark());
    // only a done task has the session that closed it and its commits; done again, it gets more
    if pic != Pic::Done {
        return set_closing(task, None, Vec::new());
    }
    let mut commits = task.commits.clone();
    for c in by.commits {
        if !commits.contains(c) {
            commits.push(c.clone());
        }
    }
    set_closing(task, by.session, commits);
}

/// Moves the tasks `ids` to `state`, in the order given. Changes `doc` only when all succeed. A
/// task that is already in the group of that state keeps its place, which is the priority the
/// owner gave it; a closed one goes to the top of the closed tasks, the newest first. A
/// task of another registered file (`others`) is not moved from here, but it blocks a `done` like
/// a task of this file. A `done` writes `by`: the id of the agent session that closes the task, as
/// its session chip (replacing one), and the commits, beside the ones it has; every other state
/// takes these chips off.
pub fn set_state(
    doc: &mut Document,
    ids: &[u64],
    state: State,
    others: &Others,
    by: Closing,
) -> Result<(), String> {
    let mut work = doc.clone();
    for &id in ids {
        let i = work.find(id).ok_or_else(|| match others.file.get(&id) {
            Some(file) => format!(
                "task {id} is a task of {}: run the command from that project",
                file.display()
            ),
            None => format!("no task with id {id}"),
        })?;
        let cur = work.tasks[i]
            .pic
            .ok_or_else(|| format!("task {id} has no valid pic"))?;
        if cur == Pic::Job {
            return Err(format!("task {id} is a job: a job never changes its pic"));
        }
        let want = state.pic();
        if state == State::Bug && matches!(cur, Pic::Done | Pic::Rip) {
            return Err(format!(
                "task {id} is closed: open it first (`tf todo {id}`)"
            ));
        }
        if state == State::Done {
            if cur == Pic::Draft {
                return Err(format!(
                    "task {id} is a draft: prepare it first (`tf todo {id}`)"
                ));
            }
            let g = Graph::new(&others.with(&work));
            if let Some(b) = g
                .next(id, Dir::BlockedBy)
                .iter()
                .find(|&&b| g.pic(b).is_some_and(Pic::is_open))
            {
                return Err(match others.file.get(b) {
                    Some(file) => format!(
                        "task {id} is blocked by the open task {b} of {}",
                        file.display()
                    ),
                    None => format!("task {id} is blocked by the open task {b}"),
                });
            }
        }
        // `todo` keeps a question a question.
        let want = if state == State::Todo && cur == Pic::Question {
            cur
        } else {
            want
        };
        let closing = matches!(state, State::Done | State::Rip);
        if !closing && cur.group() == want.group() {
            set_heading(&mut work.tasks[i], want, by);
            continue;
        }
        let mut task = work.tasks.remove(i);
        set_heading(&mut task, want, by);
        let at = insert_at(&work, want.group(), closing);
        work.tasks.insert(at, task);
    }
    *doc = work;
    Ok(())
}

/// The variable that holds the id of the Claude Code session the cli runs in.
const SESSION_VAR: &str = "CLAUDE_CODE_SESSION_ID";

fn fail(msg: &str) -> ExitCode {
    eprintln!("{msg}");
    ExitCode::FAILURE
}

/// Loads `tf.md` and the tasks of the other registered files, runs `edit`, and saves `tf.md`. A
/// file with parse problems is never written.
pub(crate) fn edit_file(
    cmd: &str,
    edit: impl FnOnce(&mut Document, &Others) -> Result<String, String>,
) -> ExitCode {
    // the writers of one file queue: the lock is held from the read to the save
    let _lock = match std::env::current_dir()
        .map_err(|e| e.to_string())
        .and_then(|d| tfmd::find_tf_md(&d))
        .and_then(|p| tfmd::lock(&p))
    {
        Ok(l) => l,
        Err(e) => return fail(&format!("tf {cmd}: {e}")),
    };
    let (path, mut doc, others) = match tfmd::load_all(cmd, None) {
        Ok(x) => x,
        Err(e) => return fail(&e),
    };
    if !doc.diagnostics.is_empty() {
        for d in &doc.diagnostics {
            eprintln!("{}:{}: {}", path.display(), d.line, d.message);
        }
        return fail(&format!(
            "tf {cmd}: {} has problems; nothing written",
            path.display()
        ));
    }
    match edit(&mut doc, &others) {
        Ok(msg) => match tfmd::save(&path, &doc) {
            Ok(()) => {
                println!("{msg}\nupdated {}", path.display());
                ExitCode::SUCCESS
            }
            Err(e) => fail(&format!("tf {cmd}: {}: {e}", path.display())),
        },
        Err(e) => fail(&format!("tf {cmd}: {e}")),
    }
}

pub const NEW_USAGE: &str = "usage: tf new <title>|--batch <title>... [--agent] [--first] [-t <tag>...] [-d <description>|-d -] [--after <id>...] [--before <id>...] [-b|-q|--bug]
  The task goes to the end of its group, as in a queue: after the last open task, or after the
  last task of the backlog with -b.
  --first   put it before the first task of its group instead
  --batch   every word of the title part is a title of its own (quote the ones with spaces); the
            options apply to all of them; no description. The first title goes first of them
  --agent   the caller is an agent: the task is open ([todo]); without it the task is a draft ([draft]), the
            task of an owner that is not prepared yet, and the agent proposes its tags in its plan
  -t        writes the tags it is given; the cli never chooses a tag, the agent does
  -d        the description (markdown); `-d -` reads it from stdin
  --after   the new task is blocked by these tasks (`<id` chips)
  --before  the new task blocks these tasks (`>id` chips)
            a link may name a task of another registered .tf (`tf list --all`); the chip is
            written on the new task only
  -b, -q    create it in the backlog ([backlog]), or as a question ([question])
  --bug     create it as a bug ([bug]): an open task that is worked root cause first; with or
            without --agent";

/// Whether a word is an option, known or not: `--word` or `-` and a letter, with no space in it.
/// An unknown one is an error: it must never end up in a title.
fn is_flag(s: &str) -> bool {
    let b = s.as_bytes();
    !s.contains(' ')
        && (s.starts_with("--") && b.len() > 2
            || b.len() > 1 && b[0] == b'-' && b[1].is_ascii_alphabetic())
}

/// The title and the options of `tf new` from its arguments; `stdin` gives the description of `-d -`.
fn parse_new(
    args: &[String],
    stdin: impl FnOnce() -> Result<String, String>,
) -> Result<(Vec<String>, NewTask), String> {
    #[derive(Clone, Copy, PartialEq)]
    enum In {
        Title,
        Tags,
        Desc,
        After,
        Before,
        Nothing,
    }
    let (mut title, mut n, mut cur, mut agent) = (vec![], NewTask::default(), In::Title, false);
    let (mut desc, mut batch): (Vec<&str>, bool) = (vec![], false);
    for a in args {
        match a.as_str() {
            "--agent" => agent = true,
            "--batch" => batch = true,
            "--first" => n.first = true,
            "-t" => cur = In::Tags,
            "-d" => cur = In::Desc,
            "--after" => cur = In::After,
            "--before" => cur = In::Before,
            // a word of its own, as `--agent`: the title may come before or after it
            "--bug" => {
                if n.pic != Pic::Todo {
                    return Err("-b, -q and --bug do not combine".into());
                }
                n.pic = Pic::Bug;
            }
            "-b" | "-q" => {
                let pic = if a == "-b" {
                    Pic::Backlog
                } else {
                    Pic::Question
                };
                if n.pic != Pic::Todo {
                    return Err("-b, -q and --bug do not combine".into());
                }
                n.pic = pic;
                cur = In::Nothing;
            }
            s if is_flag(s) => return Err(format!("unknown option `{s}`")),
            s => match cur {
                In::Title => title.push(s),
                In::Tags => n.tags.push(s.to_string()),
                In::Desc => desc.push(s),
                In::After | In::Before => {
                    let id = s
                        .parse::<u64>()
                        .map_err(|_| format!("`{s}` is not a task id"))?;
                    if cur == In::After {
                        n.after.push(id)
                    } else {
                        n.before.push(id)
                    }
                }
                In::Nothing => return Err(format!("unexpected `{s}`")),
            },
        }
    }
    if title.is_empty() {
        return Err("the title is missing".into());
    }
    if batch && !desc.is_empty() {
        return Err("--batch takes no description".into());
    }
    if !agent && n.pic == Pic::Todo {
        n.pic = Pic::Draft;
    }
    n.desc = if desc == ["-"] {
        stdin()?
    } else {
        desc.join(" ")
    };
    let titles = if batch {
        title.iter().map(|t| t.to_string()).collect()
    } else {
        vec![title.join(" ")]
    };
    Ok((titles, n))
}

fn read_stdin() -> Result<String, String> {
    let mut s = String::new();
    std::io::Read::read_to_string(&mut std::io::stdin(), &mut s)
        .map_err(|e| format!("stdin: {e}"))?;
    Ok(s)
}

pub fn run_new(args: &[String]) -> ExitCode {
    let (titles, n) = match parse_new(args, read_stdin) {
        Ok(x) => x,
        Err(e) => return fail(&format!("tf new: {e}\n{NEW_USAGE}")),
    };
    edit_file("new", |doc, others| {
        let ids = new_tasks(doc, &titles, &n, unix_now(), others)?;
        let ids: Vec<String> = ids.iter().map(u64::to_string).collect();
        Ok(format!("created {}", ids.join(" ")))
    })
}

pub const PREPARE_USAGE: &str = "usage: tf prepare <task_id> [--title <title>] [-d <description>|-d -] [-t <tag>...] [--after <id>...] [--before <id>...] [--bug|-q]
  Prepares a draft ([draft]): the agent rewrites the words of the owner, and the cli keeps the
  original title and description in an `A:` note of the task. The draft becomes an open task
  ([todo]) and keeps its id, its projects, its notes and its place in the file. Any other task is
  refused.
  --title   the new title, one line; without it the one of the draft stays
  -d        the new description (markdown); `-d -` reads it from stdin; without it the one of the
            draft stays
  -t, --after, --before
            the first tags and links, both ways (what blocks it, what it blocks), as in `tf new`
  --bug     it becomes a bug ([bug])
  -q        it becomes a question ([question])";

/// The id, the title and the options of `tf prepare`. The options are the ones of `tf new`.
fn parse_prepare(
    args: &[String],
    stdin: impl FnOnce() -> Result<String, String>,
) -> Result<(u64, Option<String>, NewTask), String> {
    let (first, rest) = args.split_first().ok_or("the task id is missing")?;
    let id = first
        .parse::<u64>()
        .map_err(|_| format!("`{first}` is not a task id"))?;
    if rest.first().is_none_or(|a| !is_flag(a)) {
        return Err("say what to write: a title, a description, tags or links".into());
    }
    if let Some(a) = rest
        .iter()
        .find(|a| matches!(a.as_str(), "--agent" | "--batch" | "--first" | "-b"))
    {
        return Err(format!("unknown option `{a}`"));
    }
    // `tf new` takes its title from the words before the options: they are put there, and the id
    // stands for a title that is not given
    let at = rest.iter().position(|a| a == "--title");
    let (mut title, mut options) = (vec![], rest.to_vec());
    if let Some(at) = at {
        let words = rest[at + 1..].iter().take_while(|a| !is_flag(a)).count();
        title = options.drain(at..=at + words).skip(1).collect();
        if title.is_empty() {
            return Err("the title is missing".into());
        }
    }
    let given = !title.is_empty();
    let mut new = vec!["--agent".to_string()];
    new.extend(if given { title } else { vec![first.clone()] });
    new.extend(options);
    let (titles, n) = parse_new(&new, stdin)?;
    Ok((id, given.then(|| titles.join(" ")), n))
}

pub fn run_prepare(args: &[String]) -> ExitCode {
    let (id, title, n) = match parse_prepare(args, read_stdin) {
        Ok(x) => x,
        Err(e) => return fail(&format!("tf prepare: {e}\n{PREPARE_USAGE}")),
    };
    edit_file("prepare", |doc, others| {
        prepare(doc, id, title.as_deref(), &n, others)?;
        Ok(format!("prepared {id}"))
    })
}

pub const STATE_USAGE: &str = "  `done` writes the id of the Claude Code session it runs in (the variable CLAUDE_CODE_SESSION_ID,\n  a UUID) as the session chip of the task, the last header line; outside Claude nothing is\n  written. `--commit <ref>` (repeatable) writes a commit of the work beside it, as the short hash git\n  gives in this folder; an unknown one is an error. Any other state takes these chips off";

/// The ids and, for a `done`, the refs of `--commit`; None when they are not what a state command
/// takes.
fn state_args(args: &[String], state: State) -> Option<(Vec<u64>, Vec<&str>)> {
    let (mut ids, mut refs) = (Vec::new(), Vec::new());
    let mut args = args.iter();
    while let Some(a) = args.next() {
        if a == "--commit" && state == State::Done {
            refs.push(args.next().filter(|r| !r.starts_with('-'))?.as_str());
        } else {
            ids.push(a.parse().ok()?);
        }
    }
    (!ids.is_empty()).then_some((ids, refs))
}

pub fn run_state(cmd: &str, state: State, args: &[String]) -> ExitCode {
    let flag = if state == State::Done {
        " [--commit <ref>]..."
    } else {
        ""
    };
    let Some((ids, refs)) = state_args(args, state) else {
        return fail(&format!("usage: tf {cmd} <task_id>...{flag}"));
    };
    let here = std::env::current_dir().unwrap_or_default();
    let commits: Result<Vec<String>, String> =
        refs.iter().map(|r| tfmd::commit(&here, r)).collect();
    let commits = match commits {
        Ok(c) => c,
        Err(e) => return fail(&format!("tf {cmd}: {e}")),
    };
    // the session that closes a task is the one the agent runs in
    let var = std::env::var(SESSION_VAR).ok();
    let session = var.as_deref().filter(|s| is_session_id(s));
    edit_file(cmd, |doc, others| {
        let by = Closing {
            session,
            commits: &commits,
        };
        set_state(doc, &ids, state, others, by)?;
        let mut note = match (state, session) {
            (State::Done, Some(s)) => format!("\nsession {s}"),
            (State::Done, None) => format!("\nno session id written: {SESSION_VAR} is not set"),
            _ => String::new(),
        };
        for c in &commits {
            note.push_str(&format!("\ncommit {c}"));
        }
        let ids: Vec<String> = ids.iter().map(u64::to_string).collect();
        Ok(format!("{cmd}: {}{note}", ids.join(" ")))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOC: &str =
        "## [todo] a\n`1`\n\n## [question] q\n`2`\n\n## [backlog] b\n`3`\n\n## [done] old\n`4`\n\n## [job] j\n`5`\n";

    fn order(d: &Document) -> Vec<u64> {
        d.tasks.iter().filter_map(|t| t.id).collect()
    }

    /// The lines of the task `id`.
    fn lines(d: &Document, id: u64) -> &[String] {
        &d.tasks[d.find(id).unwrap()].lines
    }

    fn first() -> NewTask {
        NewTask {
            first: true,
            ..NewTask::default()
        }
    }

    #[test]
    fn an_unknown_option_is_an_error_not_a_title() {
        let a = |v: &[&str]| {
            parse_new(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>(), || {
                Ok(String::new())
            })
        };
        assert!(
            a(&["--help"]).is_err()
                && a(&["title", "--bogus"]).is_err()
                && a(&["t", "-x"]).is_err()
        );
        assert!(a(&["t", "-d", "--nope"]).is_err());
        let (t, n) = a(&["a", "title", "-d", "- one", "-3 items"]).unwrap();
        assert_eq!(
            (t[0].as_str(), n.desc.as_str()),
            ("a title", "- one -3 items")
        );
        assert!(a(&["t", "-d", "-"]).is_ok());
        assert_eq!(
            a(&["--batch", "one two", "three"]).unwrap().0,
            ["one two", "three"]
        );
        assert_eq!(a(&["one", "two"]).unwrap().0, ["one two"]);
        assert!(a(&["--batch", "a", "-d", "x"]).is_err());
        assert!(a(&["--batch"]).is_err());
    }

    #[test]
    fn new_goes_last_of_the_open_and_first_when_asked() {
        let mut d = Document::parse(DOC);
        let n = NewTask {
            tags: vec!["cli".into()],
            desc: "some words".into(),
            ..NewTask::default()
        };
        let id = new_task(&mut d, "fresh one", &n, 100, &Others::default()).unwrap();
        // a queue: after the last open task, before the backlog
        assert_eq!(order(&d), [1, 2, id, 3, 4, 5]);
        assert_eq!(
            lines(&d, id),
            ["## [todo] fresh one", "`100` `cli`", "", "some words"]
        );
        let top = new_task(&mut d, "urgent", &first(), 200, &Others::default()).unwrap();
        assert_eq!(order(&d), [top, 1, 2, id, 3, 4, 5]);
        // a file with no open task: the first place of the file either way
        let mut closed = Document::parse("## [backlog] b\n`3`\n\n## [done] old\n`4`\n");
        let only = new_task(
            &mut closed,
            "x",
            &NewTask::default(),
            300,
            &Others::default(),
        );
        assert_eq!(order(&closed), [only.unwrap(), 3, 4]);
        let bad = NewTask {
            tags: vec!["123".into()],
            ..NewTask::default()
        };
        assert!(new_task(&mut d, "x", &bad, 100, &Others::default()).is_err());
        assert_eq!(
            new_task(&mut d, "y", &NewTask::default(), 100, &Others::default(),).unwrap(),
            101
        );
    }

    #[test]
    fn a_batch_makes_the_titles_in_order_at_the_end_or_at_the_top() {
        let titles = ["x", "y", "z"].map(String::from);
        let mut d = Document::parse(DOC);
        let ids = new_tasks(
            &mut d,
            &titles,
            &NewTask::default(),
            100,
            &Others::default(),
        );
        assert_eq!(ids.unwrap(), [100, 101, 102]);
        assert_eq!(order(&d), [1, 2, 100, 101, 102, 3, 4, 5]);
        assert_eq!(d.tasks[2].title, "x");
        // `--first`: the same order of the titles, before the open tasks
        let mut d = Document::parse(DOC);
        let ids = new_tasks(&mut d, &titles, &first(), 100, &Others::default());
        assert_eq!(ids.unwrap(), [102, 101, 100]);
        assert_eq!(order(&d), [102, 101, 100, 1, 2, 3, 4, 5]);
        assert_eq!(d.tasks[0].title, "x");
        // a title that is refused leaves the ids of the others unreported: the caller writes nothing
        assert!(new_tasks(
            &mut d,
            &["ok".into(), " ".into()],
            &first(),
            100,
            &Others::default()
        )
        .is_err());
    }

    #[test]
    fn done_goes_to_the_top_of_closed_and_rip_strikes() {
        let mut d = Document::parse(DOC);
        set_state(
            &mut d,
            &[1],
            State::Done,
            &Others::default(),
            Closing::default(),
        )
        .unwrap();
        assert_eq!(order(&d), [2, 3, 1, 4, 5]);
        set_state(
            &mut d,
            &[3],
            State::Rip,
            &Others::default(),
            Closing::default(),
        )
        .unwrap();
        assert_eq!(order(&d), [2, 3, 1, 4, 5]);
        assert_eq!(d.tasks[1].lines[0], "## [rip] ~~b~~");
        set_state(
            &mut d,
            &[3],
            State::Backlog,
            &Others::default(),
            Closing::default(),
        )
        .unwrap();
        assert_eq!(d.tasks[0].lines[0], "## [question] q");
        assert_eq!(order(&d), [2, 3, 1, 4, 5]);
        assert_eq!(d.tasks[1].lines[0], "## [backlog] b");
    }

    #[test]
    fn done_refuses_while_blocked_and_is_atomic() {
        let mut d = Document::parse("## [todo] a\n`1`\\\n`<2`\n\n## [todo] b\n`2`\n");
        let before = d.render();
        assert!(set_state(
            &mut d,
            &[1],
            State::Done,
            &Others::default(),
            Closing::default()
        )
        .unwrap_err()
        .contains("blocked by the open task 2"));
        assert!(set_state(
            &mut d,
            &[2, 9],
            State::Done,
            &Others::default(),
            Closing::default()
        )
        .is_err());
        assert_eq!(d.render(), before);
        set_state(
            &mut d,
            &[2, 1],
            State::Done,
            &Others::default(),
            Closing::default(),
        )
        .unwrap();
        assert_eq!(order(&d), [1, 2]);
    }

    const SESSION: &str = "d746a8bc-01a1-4548-94b5-e74de1e25e00";
    const OTHER: &str = "11111111-2222-4333-8444-555555555555";

    #[test]
    fn a_note_goes_into_the_fold_or_makes_one() {
        let mut d = Document::parse("## [todo] a\n`1`\n\nBody.\n\n## [todo] b\n`2`\n");
        add_note(&mut d.tasks[0], 'C', "Q: why\nA: because\n\nmore");
        let want = [
            "## [todo] a",
            "`1`",
            "",
            "Body.",
            "",
            "<details><summary>C</summary>",
            "",
            "C: Q: why",
            "   A: because",
            "",
            "   more",
            "",
            "</details>",
        ];
        assert_eq!(d.tasks[0].lines, want);
        add_note(&mut d.tasks[0], 'A', "second");
        assert!(d.tasks[0]
            .lines
            .contains(&"<details><summary>C · A</summary>".to_string()));
        assert_eq!(d.tasks[0].notes().len(), 2);
        assert_eq!(d.tasks[0].notes()[1], ('A', "second".to_string()));
        // a task with no body gets the fold after a blank line
        add_note(&mut d.tasks[1], 'C', "x");
        assert_eq!(d.tasks[1].lines[..3], ["## [todo] b", "`2`", ""]);
        assert!(d.diagnostics.is_empty());
    }

    #[test]
    fn done_writes_the_session_and_any_other_state_takes_it_off() {
        let mut d = Document::parse("## [todo] a\n`1` `x`\\\n`/p`\n\nBody.\n\n## [todo] b\n`2`\n");
        let state = |d: &mut Document, id: u64, s: State, session: Option<&str>| {
            set_state(
                d,
                &[id],
                s,
                &Others::default(),
                Closing {
                    session,
                    commits: &[],
                },
            )
            .unwrap();
        };
        state(&mut d, 1, State::Done, Some(SESSION));
        assert_eq!(
            lines(&d, 1)[..4],
            [
                "## [done] a",
                "`1` `x`\\",
                "`/p`\\",
                &format!("`{SESSION}`")
            ]
        );
        assert_eq!(
            d.tasks[d.find(1).unwrap()].session.as_deref(),
            Some(SESSION)
        );
        // done again, in another session: the chip is replaced, never doubled
        state(&mut d, 1, State::Done, Some(OTHER));
        assert_eq!(lines(&d, 1)[3], format!("`{OTHER}`"));
        assert_eq!(
            lines(&d, 1).iter().filter(|l| l.contains(SESSION)).count(),
            0
        );
        // outside Claude: no session, and a done task has none
        state(&mut d, 1, State::Done, None);
        assert_eq!(lines(&d, 1)[..3], ["## [done] a", "`1` `x`\\", "`/p`"]);
        // a task with one header line
        state(&mut d, 2, State::Done, Some(SESSION));
        assert_eq!(
            lines(&d, 2)[..3],
            ["## [done] b", "`2`\\", &format!("`{SESSION}`")]
        );
        // reopened: the chip goes, and the line before it loses its `\`
        state(&mut d, 2, State::Todo, Some(SESSION));
        assert_eq!(lines(&d, 2), ["## [todo] b", "`2`"]);
        assert!(d.tasks[d.find(2).unwrap()].session.is_none());
        state(&mut d, 1, State::Done, Some(SESSION));
        state(&mut d, 1, State::Rip, Some(SESSION));
        assert_eq!(lines(&d, 1)[..3], ["## [rip] ~~a~~", "`1` `x`\\", "`/p`"]);
        assert!(Document::parse(&d.render()).diagnostics.is_empty());
        // a tag may not look like a session id
        assert!(check_tag(SESSION).is_err() && check_tag("session").is_ok());
    }

    #[test]
    fn jobs_never_change() {
        let mut d = Document::parse(DOC);
        assert!(set_state(
            &mut d,
            &[5],
            State::Done,
            &Others::default(),
            Closing::default()
        )
        .is_err());
    }

    fn args(s: &str) -> Vec<String> {
        s.split(' ').map(str::to_string).collect()
    }

    #[test]
    fn new_keeps_a_markdown_description_and_writes_links() {
        let mut d = Document::parse(DOC);
        let n = NewTask {
            desc: "Words\n\n* one\n* two".into(),
            after: vec![1],
            before: vec![3],
            ..NewTask::default()
        };
        new_task(&mut d, "linked", &n, 100, &Others::default()).unwrap();
        assert_eq!(
            lines(&d, 100),
            [
                "## [todo] linked",
                "`100`\\",
                "`<1` `>3`",
                "",
                "Words",
                "",
                "* one",
                "* two"
            ]
        );
    }

    #[test]
    fn new_in_the_backlog_and_as_a_question() {
        let mut d = Document::parse(DOC);
        let b = NewTask {
            pic: Pic::Backlog,
            ..NewTask::default()
        };
        let q = NewTask {
            pic: Pic::Question,
            ..NewTask::default()
        };
        let (bid, qid) = (
            new_task(&mut d, "b", &b, 100, &Others::default()).unwrap(),
            new_task(&mut d, "q", &q, 100, &Others::default()).unwrap(),
        );
        assert_eq!(order(&d), [1, 2, qid, 3, bid, 4, 5]);
        assert_eq!(lines(&d, qid)[0], "## [question] q");
        assert_eq!(lines(&d, bid)[0], "## [backlog] b");
        // `--first` is the first of the group of the task, not of the file
        let b = NewTask { first: true, ..b };
        let top = new_task(&mut d, "b2", &b, 200, &Others::default()).unwrap();
        assert_eq!(order(&d), [1, 2, qid, top, 3, bid, 4, 5]);
    }

    #[test]
    fn new_refuses_unknown_ids_and_cycles() {
        let mut d = Document::parse("## [todo] a\n`1`\\\n`>2`\n\n## [todo] b\n`2`\n");
        let unknown = NewTask {
            after: vec![9],
            ..NewTask::default()
        };
        assert!(new_task(&mut d, "x", &unknown, 100, &Others::default())
            .unwrap_err()
            .contains("no task with id 9"));
        // 1 blocks 2: a task blocked by 2 cannot block 1
        let cycle = NewTask {
            after: vec![2],
            before: vec![1],
            ..NewTask::default()
        };
        assert!(new_task(&mut d, "x", &cycle, 100, &Others::default())
            .unwrap_err()
            .contains("cycle"));
        assert_eq!(d.tasks.len(), 2);
    }

    #[test]
    fn a_task_of_a_human_is_a_draft_and_of_an_agent_is_open() {
        let none = || Err("no stdin".to_string());
        let (_, n) = parse_new(&args("t -t a"), none).unwrap();
        assert_eq!((n.pic, n.tags), (Pic::Draft, vec!["a".to_string()]));
        assert_eq!(
            parse_new(&args("--agent t"), none).unwrap().1.pic,
            Pic::Todo
        );
        assert_eq!(
            parse_new(&args("t --agent -b"), none).unwrap().1.pic,
            Pic::Backlog
        );
        assert_eq!(parse_new(&args("t -q"), none).unwrap().1.pic, Pic::Question);
        let mut d = Document::parse(DOC);
        let id = new_task(
            &mut d,
            "mine",
            &parse_new(&args("mine"), none).unwrap().1,
            100,
            &Others::default(),
        )
        .unwrap();
        assert_eq!(lines(&d, id)[0], "## [draft] mine");
        assert!(set_state(
            &mut d,
            &[id],
            State::Done,
            &Others::default(),
            Closing::default()
        )
        .unwrap_err()
        .contains("draft"));
        set_state(
            &mut d,
            &[id],
            State::Todo,
            &Others::default(),
            Closing::default(),
        )
        .unwrap();
        assert_eq!(d.tasks[d.find(id).unwrap()].lines[0], "## [todo] mine");
    }

    #[test]
    fn a_bug_is_an_open_task_with_a_pic_of_its_own() {
        let none = || Err("no stdin".to_string());
        // with or without `--agent`: the flag says what it is
        for line in ["t --bug", "t --agent --bug"] {
            assert_eq!(parse_new(&args(line), none).unwrap().1.pic, Pic::Bug);
        }
        // the flag stands before the title or after it, as `--agent` does
        let (t, n) = parse_new(&args("--agent --bug it breaks -t cli"), none).unwrap();
        assert_eq!((t[0].as_str(), n.pic), ("it breaks", Pic::Bug));
        assert_eq!(n.tags, ["cli"]);
        let mut d = Document::parse(DOC);
        let bug = NewTask {
            pic: Pic::Bug,
            ..first()
        };
        let id = new_task(&mut d, "it breaks", &bug, 100, &Others::default()).unwrap();
        assert_eq!(d.tasks[0].lines[0], "## [bug] it breaks");
        assert_eq!(order(&d), [id, 1, 2, 3, 4, 5]);
        // the file reads back as it was written
        let again = Document::parse(&d.render());
        assert_eq!(again.tasks[0].pic, Some(Pic::Bug));
        assert!(again.diagnostics.is_empty());
        // `bug` marks an open task where it stands, `todo` makes it a plain task again
        set_state(
            &mut d,
            &[1, 2],
            State::Bug,
            &Others::default(),
            Closing::default(),
        )
        .unwrap();
        assert_eq!(order(&d), [id, 1, 2, 3, 4, 5]);
        assert_eq!(d.tasks[1].lines[0], "## [bug] a");
        assert_eq!(d.tasks[2].lines[0], "## [bug] q");
        set_state(
            &mut d,
            &[1],
            State::Todo,
            &Others::default(),
            Closing::default(),
        )
        .unwrap();
        assert_eq!(d.tasks[1].lines[0], "## [todo] a");
        // a task of the backlog comes to the open ones; a closed one and a job are refused
        set_state(
            &mut d,
            &[3],
            State::Bug,
            &Others::default(),
            Closing::default(),
        )
        .unwrap();
        assert_eq!(order(&d), [id, 1, 2, 3, 4, 5]);
        assert_eq!(d.tasks[3].lines[0], "## [bug] b");
        assert!(set_state(
            &mut d,
            &[4],
            State::Bug,
            &Others::default(),
            Closing::default()
        )
        .unwrap_err()
        .contains("closed"));
        assert!(set_state(
            &mut d,
            &[5],
            State::Bug,
            &Others::default(),
            Closing::default()
        )
        .is_err());
        // it closes as any task
        set_state(
            &mut d,
            &[id],
            State::Done,
            &Others::default(),
            Closing::default(),
        )
        .unwrap();
        assert_eq!(d.tasks[d.find(id).unwrap()].lines[0], "## [done] it breaks");
    }

    #[test]
    fn a_task_that_stays_in_its_group_keeps_its_place() {
        let mut d =
            Document::parse("## [draft] mine\n`1`\n\n## [todo] a\n`2`\n\n## [todo] b\n`3`\n");
        set_state(
            &mut d,
            &[1],
            State::Todo,
            &Others::default(),
            Closing::default(),
        )
        .unwrap();
        assert_eq!(order(&d), [1, 2, 3]);
        assert_eq!(d.tasks[0].lines[0], "## [todo] mine");
        // to another group it goes: the backlog comes after the open tasks
        set_state(
            &mut d,
            &[1],
            State::Backlog,
            &Others::default(),
            Closing::default(),
        )
        .unwrap();
        assert_eq!(order(&d), [2, 3, 1]);
    }

    #[test]
    fn a_prepared_draft_keeps_the_words_of_the_owner_in_a_note() {
        let src = "## [todo] a\n`1`\n\n## [draft] teh thing\n`2` `old`\\\n`/app`\\\n`<1`\n\nits brokn\n\n\
                   <details><summary>C</summary>\n\nC: hurry\n\n</details>\n\n## [draft] z\n`3`\n";
        let mut d = Document::parse(src);
        let n = NewTask {
            tags: vec!["old".into(), "cli".into()],
            desc: "It is broken.".into(),
            before: vec![3],
            ..NewTask::default()
        };
        prepare(&mut d, 2, Some("fix the thing"), &n, &Others::default()).unwrap();
        assert_eq!(order(&d), [1, 2, 3], "the place stays");
        let want =
            "## [todo] fix the thing\n`2` `old` `cli`\\\n`/app`\\\n`<1` `>3`\n\nIt is broken.\n\n\
                    <details><summary>C · A</summary>\n\nC: hurry\n\n\
                    A: Original wording: teh thing\n\n   its brokn\n\n</details>";
        assert_eq!(lines(&d, 2).join("\n"), want);
        // the file it makes is right
        assert!(Document::parse(&d.render()).diagnostics.is_empty());
        // without a new description the one of the draft stays, and the note has the title only
        let bug = NewTask {
            pic: Pic::Bug,
            ..NewTask::default()
        };
        let mut d = Document::parse("## [draft] x\n`1`\n\nBody.\n");
        prepare(&mut d, 1, Some("y"), &bug, &Others::default()).unwrap();
        let task = &d.tasks[0];
        assert_eq!(
            (task.pic, task.description()),
            (Some(Pic::Bug), "Body.".into())
        );
        assert_eq!(task.notes(), [('A', "Original wording: x".to_string())]);
        // and without a title the one of the draft stays: the note has what was replaced only
        let desc = NewTask {
            desc: "New.".into(),
            ..NewTask::default()
        };
        for (src, notes) in [
            (
                "## [draft] x\n`1`\n\nBody.\n",
                vec!["Original wording: Body."],
            ),
            ("## [draft] x\n`1`\n", vec![]),
        ] {
            let mut d = Document::parse(src);
            prepare(&mut d, 1, None, &desc, &Others::default()).unwrap();
            let task = &d.tasks[0];
            assert_eq!(task.lines[0], "## [todo] x");
            assert_eq!(task.description(), "New.");
            let have: Vec<String> = task.notes().into_iter().map(|n| n.1).collect();
            assert_eq!(have, notes);
        }
    }

    #[test]
    fn a_long_original_is_wrapped_inside_the_width() {
        let long = "word ".repeat(60);
        let mut d = Document::parse(&format!("## [draft] {long}\n`1`\n"));
        prepare(
            &mut d,
            1,
            Some("short"),
            &NewTask::default(),
            &Others::default(),
        )
        .unwrap();
        let all = &d.tasks[0].lines;
        assert!(all.iter().all(|l| l.chars().count() <= WIDTH), "{all:?}");
        let note = d.tasks[0].notes()[0].1.replace('\n', " ");
        assert_eq!(note, format!("Original wording: {}", long.trim()));
    }

    #[test]
    fn prepare_takes_a_draft_only_and_changes_nothing_on_an_error() {
        let src = "## [todo] a\n`1`\\\n`>2`\n\n## [draft] b\n`2`\n";
        let mut d = Document::parse(src);
        let none = NewTask::default();
        let mut run = |id, title: &str, n: &NewTask| {
            let e = prepare(&mut d, id, Some(title), n, &Others::default()).unwrap_err();
            assert_eq!(d.render(), Document::parse(src).render());
            e
        };
        assert!(run(1, "x", &none).contains("not a draft"));
        assert!(run(9, "x", &none).contains("no task"));
        assert!(run(2, " ", &none).contains("title"));
        let links = |after: &[u64], before: &[u64]| NewTask {
            after: after.to_vec(),
            before: before.to_vec(),
            ..NewTask::default()
        };
        assert!(run(2, "x", &links(&[9], &[])).contains("no task with id 9"));
        // 1 blocks 2, so 2 cannot block 1; nor can a task block itself
        assert!(run(2, "x", &links(&[], &[1])).contains("cycle"));
        assert!(run(2, "x", &links(&[2], &[])).contains("cycle"));
    }

    #[test]
    fn arguments_of_prepare() {
        let none = || Err("no stdin".to_string());
        let (id, title, n) =
            parse_prepare(&args("7 -t a b --title new words --after 3 --bug"), none).unwrap();
        assert_eq!(
            (id, title.as_deref(), n.pic),
            (7, Some("new words"), Pic::Bug)
        );
        assert_eq!(
            (n.tags, n.after),
            (vec!["a".to_string(), "b".into()], vec![3])
        );
        assert_eq!(
            parse_prepare(&args("7 --title t"), none).unwrap().2.pic,
            Pic::Todo
        );
        let (_, title, n) = parse_prepare(&args("7 -d some text --before 4"), none).unwrap();
        assert_eq!(
            (title, n.desc.as_str(), n.before),
            (None, "some text", vec![4])
        );
        for bad in [
            "",
            "x --title t",
            "7",
            "7 --title",
            "7 t",
            "7 --title t --first",
            "7 z --title t",
        ] {
            assert!(parse_prepare(&args(bad), none).is_err(), "{bad}");
        }
    }

    #[test]
    fn arguments_of_new() {
        let none = || Err("no stdin".to_string());
        let (t, n) = parse_new(
            &args("my title --agent -t a b -d some words --after 1 2 --before 3 -b"),
            none,
        )
        .unwrap();
        assert_eq!(
            (t[0].as_str(), n.tags, n.desc.as_str()),
            ("my title", vec!["a".to_string(), "b".into()], "some words")
        );
        assert_eq!(
            (n.after, n.before, n.pic, n.first),
            (vec![1, 2], vec![3], Pic::Backlog, false)
        );
        // `--first` is a word of its own, before the title or after it
        for line in ["--first my title", "my --first title -t a"] {
            let (t, n) = parse_new(&args(line), none).unwrap();
            assert_eq!((t[0].as_str(), n.first), ("my title", true));
        }
        assert!(parse_new(&args("t -b stray"), none).is_err());
        assert!(parse_new(&args("t --after x"), none).is_err());
        assert!(parse_new(&args("t -b -q"), none).is_err());
        assert!(parse_new(&args("t --bug -q"), none).is_err());
        assert!(parse_new(&args("t -q --bug"), none).is_err());
        let (_, n) = parse_new(&args("t -d -"), || Ok("from\nstdin".into())).unwrap();
        assert_eq!(n.desc, "from\nstdin");
    }
}
