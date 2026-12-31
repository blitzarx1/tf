//! `tf new`, `tf type` and the state commands `tf todo|backlog|done|rip`: the deterministic edits of `tf.md`.

use crate::tfmd::graph::{Dir, Graph};
use crate::tfmd::parser::{commit_of, is_session_id, Document, Kind, Pic, Priority, Task};
use crate::tfmd::wrap::{markdown, markdown_to, wrap_words, WIDTH};
use crate::tfmd::{self, Others, World};
use crate::{session, tags};
use std::path::Path;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

pub(crate) fn check_tag(tag: &str) -> Result<(), String> {
    let bad = tag.is_empty()
        || tag.chars().all(|c| c.is_ascii_digit())
        || is_session_id(tag)
        || tag.starts_with(['#', '<', '>', '^', '/', '@', '!', '+'])
        || tag.contains(|c: char| c.is_whitespace() || c == '`');
    if bad {
        Err(format!("`{tag}` is not a valid tag"))
    } else {
        Ok(())
    }
}

/// Index where a task of `group` with the priority `level` is inserted: after the last task that
/// goes before it or beside it (`top`: before the first one beside it or after it, so a closed task
/// goes to the top). The groups go in their order, and inside the open tasks and the backlog the
/// priorities in theirs; a closed task and a job have no order by priority.
fn insert_at(doc: &Document, group: u8, level: Priority, top: bool) -> usize {
    let rank = |group: u8, level: Priority| match group {
        0 | 1 => (group, level as u8),
        _ => (group, 0),
    };
    let own = rank(group, level);
    let of = |t: &Task| rank(t.group(), t.level());
    if top {
        doc.tasks
            .iter()
            .position(|t| of(t) >= own)
            .unwrap_or(doc.tasks.len())
    } else {
        doc.tasks
            .iter()
            .rposition(|t| of(t) <= own)
            .map_or(0, |i| i + 1)
    }
}

/// The most characters of a title: it is the title of the commit too. It binds what an agent and a model write; an
/// owner may type a longer one, which the grooming shortens.
pub const TITLE: usize = 50;

/// Refuses the title of an agent that is longer than `TITLE`.
pub fn check_title(title: &str) -> Result<(), String> {
    match title.trim().chars().count() {
        n if n > TITLE => Err(format!(
            "the title has {n} characters, at most {TITLE}: it is the title of the commit"
        )),
        _ => Ok(()),
    }
}

/// The words of `title` that fit in `TITLE` with `end` after them when some do not.
pub fn fit_title(title: &str, end: &str) -> String {
    if title.chars().count() <= TITLE {
        return title.to_string();
    }
    let most = TITLE - end.chars().count();
    // one character more: a word may end just there
    let start: String = title.chars().take(most + 1).collect();
    let words = start.rfind(char::is_whitespace).map(|at| &start[..at]);
    let cut = match words.map(str::trim_end).filter(|w| !w.is_empty()) {
        Some(words) => words.to_string(),
        None => title.chars().take(most).collect(),
    };
    // a pair of backticks that is cut in two would take the text after it
    let cut = match cut.matches('`').count() % 2 {
        0 => cut,
        _ => cut.replacen('`', "", cut.matches('`').count()),
    };
    format!("{}{end}", cut.trim_end_matches([',', ';', ':', ' ']))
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
    /// The tasks the new one came from (`^id` chips).
    pub cause: Vec<u64>,
    pub pic: Pic,
    /// The type; None: a plain task for `new_task`, and for `prepare` the one the task has.
    pub kind: Option<Kind>,
    pub priority: Option<Priority>,
    /// Put it before the first task of its priority in its group (`--first`), not after the last one.
    pub first: bool,
}

impl Default for NewTask {
    fn default() -> Self {
        NewTask {
            tags: vec![],
            desc: String::new(),
            after: vec![],
            before: vec![],
            cause: vec![],
            pic: Pic::Todo,
            kind: None,
            priority: None,
            first: false,
        }
    }
}

/// The links must name tasks of the file or of another registered one (`others`) and must not
/// make a cycle: the new task is blocked by `after` and blocks `before`, so a cycle is an `after`
/// task that `before` already blocks.
fn check_links(doc: &Document, n: &NewTask, others: &Others) -> Result<(), String> {
    let all = others.with(doc);
    for id in n.after.iter().chain(&n.before).chain(&n.cause) {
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

/// The header lines of an open task: the id, the type, the priority and the tags, the projects, the
/// links. Every line but the last ends with `\`.
#[allow(clippy::too_many_arguments)]
fn header_lines(
    id: u64,
    kind: Kind,
    priority: Option<Priority>,
    tags: &[String],
    projects: &[String],
    after: &[u64],
    before: &[u64],
    causes: &[u64],
) -> Vec<String> {
    let chips = |v: &[String]| {
        let v: Vec<String> = v.iter().map(|c| format!("`{c}`")).collect();
        v.join(" ")
    };
    let mut first = vec![id.to_string()];
    first.extend(kind.chip());
    first.extend(priority.map(Priority::chip));
    first.extend(tags.iter().cloned());
    let mut header = vec![chips(&first)];
    if !projects.is_empty() {
        header.push(chips(projects));
    }
    let links: Vec<String> = after
        .iter()
        .map(|i| format!("<{i}"))
        .chain(before.iter().map(|i| format!(">{i}")))
        .chain(causes.iter().map(|i| format!("^{i}")))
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
    if !matches!(n.pic, Pic::Draft | Pic::Todo | Pic::Backlog) {
        return Err("a new task is a draft, open or in the backlog".into());
    }
    if n.kind == Some(Kind::Job) && (n.pic != Pic::Todo || n.priority.is_some()) {
        return Err("a job is open from the start and has no priority".into());
    }
    n.tags.iter().try_for_each(|t| check_tag(t))?;
    check_links(doc, n, others)?;
    let mut id = now;
    while doc.find(id).is_some() || others.file.contains_key(&id) {
        id += 1;
    }
    let header = header_lines(
        id,
        n.kind.unwrap_or_default(),
        n.priority,
        &n.tags,
        &[],
        &n.after,
        &n.before,
        &n.cause,
    );
    let mut text = format!("## {} {title}\n{}", n.pic.mark(), header.join("\n"));
    let desc = markdown(&n.desc);
    if !desc.is_empty() {
        text.push_str("\n\n");
        text.push_str(&desc.join("\n"));
    }
    let mut diags = vec![];
    let task = Task::parse(0, text.lines().map(str::to_string).collect(), &mut diags);
    let at = insert_at(doc, task.group(), task.level(), n.first);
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

/// Why a command cannot edit the task `id`, which the file does not have.
fn not_here(id: u64, others: &Others) -> String {
    match others.file.get(&id) {
        Some(file) => format!(
            "task {id} is a task of {}: run the command from that project",
            file.display()
        ),
        None => format!("no task with id {id}"),
    }
}

/// Prepares the draft or the task of the backlog `id`: writes the title and the description the agent made of the words of the
/// owner, and keeps those words in an `A:` note. `n` has the tags and the links to add, the
/// description (empty: the one of the draft stays), the status and the type the draft gets (None: the
/// type of the draft stays). What stays as it
/// was is not in the note. The id, the tags,
/// the projects, the links, the notes and the place in the file stay. Changes `doc` only when all
/// is right.
pub fn prepare(
    doc: &mut Document,
    id: u64,
    title: &str,
    n: &NewTask,
    others: &Others,
) -> Result<(), String> {
    let title = title.trim();
    if title.is_empty() || title.contains('\n') {
        return Err("the title is one non-empty line".into());
    }
    let at = doc.find(id).ok_or_else(|| not_here(id, others))?;
    if !matches!(doc.tasks[at].pic, Some(Pic::Draft | Pic::Backlog)) {
        return Err(format!(
            "task {id} is no draft and not in the backlog: only such a task is prepared"
        ));
    }
    rework(doc, at, title, n, "Original wording", others)
}

/// The place of the fold in the lines of a body, or their end when the task has none.
fn fold_at(task: &Task, body: &[String]) -> usize {
    let fold = |l: &String| task.has_fold && l.starts_with("<details>");
    body.iter().position(fold).unwrap_or(body.len())
}

/// Puts the description `desc` in the place of the one of `old`, after the heading and the header `lines`; the
/// fold stays.
fn with_desc(old: &Task, mut lines: Vec<String>, desc: Vec<String>) -> Vec<String> {
    let body = &old.lines[old.header().len()..];
    for part in [&desc[..], &body[fold_at(old, body)..]] {
        if !part.is_empty() {
            lines.push(String::new());
            lines.extend_from_slice(part);
        }
    }
    lines
}

/// `prepare` of the task at `at`, whatever its status; `said` names the note that keeps the old words.
fn rework(
    doc: &mut Document,
    at: usize,
    title: &str,
    n: &NewTask,
    said: &str,
    others: &Others,
) -> Result<(), String> {
    let old = &doc.tasks[at];
    let id = old.id.unwrap_or(0);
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
        n.kind.unwrap_or(old.kind),
        old.priority,
        &joined(&old.tags, &n.tags),
        &old.projects,
        &joined(&old.blocked_by, &n.after),
        &joined(&old.blocking, &n.before),
        &joined(&old.causes, &n.cause),
    );
    let mut lines = vec![format!("## {} {title}", n.pic.mark())];
    lines.extend(header.iter().flat_map(|h| h.lines()).map(str::to_string));
    let body = &old.lines[old.header().len()..];
    let desc = markdown(&n.desc);
    let mut original: Vec<&str> = vec![];
    if title != old.title {
        original.push(&old.title);
    }
    let was = body[..fold_at(old, body)].join("\n");
    if desc.is_empty() {
        lines.extend_from_slice(body);
    } else {
        // the lines as the owner wrote them, code blocks included
        if desc.join("\n").trim() != was.trim() {
            original.push(was.trim());
        }
        lines = with_desc(old, lines, desc);
    }
    original.retain(|o| !o.is_empty());
    let mut diags = vec![];
    let mut task = Task::parse(old.line, lines, &mut diags);
    if !original.is_empty() {
        let note = format!("{said}: {}", original.join("\n\n"));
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

/// `tf edit`: the owner writes the title or the description of a draft or of a task of the backlog anew; None
/// leaves it, and an empty description takes it off. All the rest stays, and no note is written: the words are
/// the owner's before and after.
pub fn edit(
    doc: &mut Document,
    id: u64,
    title: Option<&str>,
    desc: Option<&str>,
    others: &Others,
) -> Result<(), String> {
    let at = doc.find(id).ok_or_else(|| not_here(id, others))?;
    let old = &doc.tasks[at];
    let pic = old.pic.filter(|p| matches!(p, Pic::Draft | Pic::Backlog));
    let pic = pic.ok_or(format!(
        "task {id} is no draft and not in the backlog: only such a task is edited"
    ))?;
    let title = title.unwrap_or(&old.title).trim();
    if title.is_empty() || title.contains(['\n', '\r']) {
        return Err("the title is one non-empty line".into());
    }
    let mut lines = old.lines.clone();
    lines[0] = format!("## {} {title}", pic.mark());
    if let Some(desc) = desc {
        lines.truncate(old.header().len());
        lines = with_desc(old, lines, markdown(desc));
    }
    doc.tasks[at] = Task::parse(old.line, lines, &mut vec![]);
    Ok(())
}

/// `tf prepare`: `prepare`, then the move to the status `to`, in one change. A draft becomes `[todo]` and
/// nothing else, and an open task (no job) stays one, in its place; a task of the backlog stays there when `to` names no other status. `why` is the reason
/// of a cancelled one, which stays in a note.
pub fn prepare_to(
    doc: &mut Document,
    id: u64,
    title: &str,
    n: &NewTask,
    (to, why): (Option<State>, &str),
    others: &Others,
) -> Result<(), String> {
    let at = doc.find(id).ok_or_else(|| not_here(id, others))?;
    let backlog = doc.tasks[at].pic == Some(Pic::Backlog);
    let open = doc.tasks[at].pic == Some(Pic::Todo) && doc.tasks[at].kind != Kind::Job;
    if !backlog && to.is_some_and(|t| t != State::Todo) {
        return Err(format!(
            "task {id}: a draft becomes `todo` only, and an open task stays one"
        ));
    }
    let mut work = doc.clone();
    let pic = if backlog { Pic::Backlog } else { Pic::Todo };
    let n = NewTask { pic, ..n.clone() };
    if open {
        // the first words of the owner are in another note
        let said = "Wording before it was groomed again";
        rework(&mut work, at, title, &n, said, others)?;
    } else {
        prepare(&mut work, id, title, &n, others)?;
    }
    if let Some(to) = to.filter(|_| backlog) {
        set_state(&mut work, &[id], to, others, Closing::default())?;
        let why = why.split_whitespace().collect::<Vec<_>>().join(" ");
        if to == State::Rip && !why.is_empty() {
            let at = work.find(id).ok_or_else(|| not_here(id, others))?;
            let note = markdown_to(WIDTH - 3, &format!("Rip at the grooming: {why}"));
            add_note(&mut work.tasks[at], 'A', &note.join("\n"));
        }
    }
    *doc = work;
    Ok(())
}

/// Writes a question the owner answered: a closed question (`[done]` `!question`) at the top of the
/// closed tasks, with the answer as its `C:` note, in the owner's words. `of` are the tasks it was
/// asked about: each gets the link `<question`, and the question the tags of all of them. `causes` are the
/// tasks that left its case open (`^`). Returns the id.
pub fn new_answered(
    doc: &mut Document,
    title: &str,
    desc: &str,
    answer: &str,
    of: &[u64],
    causes: Vec<u64>,
    now: u64,
    others: &Others,
) -> Result<u64, String> {
    let mut tags: Vec<String> = Vec::new();
    for t in of
        .iter()
        .filter_map(|id| doc.find(*id))
        .flat_map(|i| &doc.tasks[i].tags)
    {
        if !tags.contains(t) {
            tags.push(t.clone());
        }
    }
    let n = NewTask {
        tags,
        desc: desc.into(),
        kind: Some(Kind::Question),
        cause: causes,
        ..NewTask::default()
    };
    let id = new_task(doc, title, &n, now, others)?;
    set_state(doc, &[id], State::Done, others, Closing::default())?;
    if let Some(i) = doc.find(id) {
        // the note hangs at column 3
        let answer = markdown_to(WIDTH - 3, answer).join("\n");
        add_note(&mut doc.tasks[i], 'C', &answer);
    }
    for own in of.iter().copied() {
        let Some(i) = doc.find(own) else { continue };
        let old = &doc.tasks[i];
        let mut after = old.blocked_by.clone();
        after.push(id);
        let header = header_lines(
            own,
            old.kind,
            old.priority,
            &old.tags,
            &old.projects,
            &after,
            &old.blocking,
            &old.causes,
        );
        let mut lines = vec![old.lines[0].clone()];
        lines.extend(header.iter().flat_map(|h| h.lines()).map(str::to_string));
        lines.extend_from_slice(&old.lines[old.header().len()..]);
        let (session, commits) = (old.session.clone(), old.commits.clone());
        let mut task = Task::parse(old.line, lines, &mut vec![]);
        set_closing(&mut task, session.as_deref(), commits);
        doc.tasks[i] = task;
    }
    Ok(id)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Todo,
    Backlog,
    Done,
    Rip,
}

impl State {
    fn pic(self) -> Pic {
        match self {
            State::Todo => Pic::Todo,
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

/// A title without the strike of a cancelled task.
pub fn bare_title(title: &str) -> &str {
    title.trim_start_matches("~~").trim_end_matches("~~")
}

fn set_heading(task: &mut Task, pic: Pic, by: Closing) {
    let title = bare_title(&task.title).to_string();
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

/// Moves the tasks `ids` to `state`, in the order given; their type stays. Changes `doc` only when
/// all succeed. A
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
        let i = work.find(id).ok_or_else(|| not_here(id, others))?;
        let cur = work.tasks[i]
            .pic
            .ok_or_else(|| format!("task {id} has no valid pic"))?;
        if work.tasks[i].kind == Kind::Job {
            return Err(format!(
                "task {id} is a job: a job never changes its status"
            ));
        }
        let want = state.pic();
        if state == State::Done {
            if cur == Pic::Draft {
                return Err(format!(
                    "task {id} is a draft: prepare it first (`tf todo {id}`)"
                ));
            }
            let g = Graph::new(&others.with(&work));
            if let Some(b) = g.next(id, Dir::BlockedBy).iter().find(|&&b| g.is_open(b)) {
                return Err(match others.file.get(b) {
                    Some(file) => format!(
                        "task {id} is blocked by the open task {b} of {}",
                        file.display()
                    ),
                    None => format!("task {id} is blocked by the open task {b}"),
                });
            }
        }
        let closing = matches!(state, State::Done | State::Rip);
        if !closing && cur.group() == want.group() {
            set_heading(&mut work.tasks[i], want, by);
            continue;
        }
        let mut task = work.tasks.remove(i);
        set_heading(&mut task, want, by);
        let at = insert_at(&work, want.group(), task.level(), closing);
        work.tasks.insert(at, task);
    }
    *doc = work;
    Ok(())
}

/// Gives the tasks `ids` the type `kind`, in any status; each keeps its place. Changes `doc` only when
/// all succeed. A job stays a job, and no other task becomes one: a job is written with its
/// instructions, not turned into.
pub fn set_kind(
    doc: &mut Document,
    ids: &[u64],
    kind: Kind,
    others: &Others,
) -> Result<(), String> {
    let mut work = doc.clone();
    for &id in ids {
        let i = work.find(id).ok_or_else(|| not_here(id, others))?;
        let task = &mut work.tasks[i];
        if task.kind == Kind::Job || kind == Kind::Job {
            return Err(format!(
                "task {id}: a job is no other type, before or after"
            ));
        }
        // the chip stands after the id, on the first header line
        let chip = |k: Kind| k.chip().map_or(String::new(), |c| format!(" `{c}`"));
        let line = task.lines[1].replacen(&chip(task.kind), "", 1);
        let own = format!("`{id}`");
        let mut lines = task.lines.clone();
        lines[1] = line.replacen(&own, &format!("{own}{}", chip(kind)), 1);
        let mut diags = vec![];
        *task = Task::parse(task.line, lines, &mut diags);
        if task.kind != kind || !diags.is_empty() {
            return Err(format!("task {id}: its type is not right after its id"));
        }
    }
    *doc = work;
    Ok(())
}

/// Gives the tasks `ids` the priority `to` (None: takes it off). An open task and one of the backlog
/// go after the last task of the new priority, in the order given, so the file stays the order of the
/// work; one that counts as it did keeps its place, and so does a closed one. Changes `doc` only when
/// all succeed.
pub fn set_priority(
    doc: &mut Document,
    ids: &[u64],
    to: Option<Priority>,
    others: &Others,
) -> Result<(), String> {
    let mut work = doc.clone();
    for &id in ids {
        let i = work.find(id).ok_or_else(|| not_here(id, others))?;
        let old = &work.tasks[i];
        if old.kind == Kind::Job {
            return Err(format!("task {id} is a job: a job has no priority"));
        }
        let was = old.level();
        // the chip stands after the id and the type, on the first header line
        let chip = |c: Option<String>| c.map_or(String::new(), |c| format!(" `{c}`"));
        let line = old.lines[1].replacen(&chip(old.priority.map(Priority::chip)), "", 1);
        let own = format!("`{id}`{}", chip(old.kind.chip()));
        let mut lines = old.lines.clone();
        lines[1] = line.replacen(&own, &format!("{own}{}", chip(to.map(Priority::chip))), 1);
        let mut diags = vec![];
        let task = Task::parse(old.line, lines, &mut diags);
        if task.priority != to || !diags.is_empty() {
            return Err(format!(
                "task {id}: its first header line does not start with the id and the type"
            ));
        }
        work.tasks[i] = task;
        if work.tasks[i].level() != was && work.tasks[i].group() < 2 {
            let task = work.tasks.remove(i);
            let at = insert_at(&work, task.group(), task.level(), false);
            work.tasks.insert(at, task);
        }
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
    let path = std::env::current_dir()
        .map_err(|e| e.to_string())
        .and_then(|d| tfmd::find_tf_md(&d));
    match path.and_then(|p| Ok((edit_path(cmd, &p, edit)?, p))) {
        Ok((msg, path)) => {
            println!("{msg}\nupdated {}", path.display());
            ExitCode::SUCCESS
        }
        // an error of a read names the command already
        Err(e) if e.starts_with("tf ") => fail(&e),
        Err(e) => fail(&format!("tf {cmd}: {e}")),
    }
}

/// `edit_file` on the `tf.md` at `path`, for a caller whose stdout is not for people: returns the
/// message of the edit.
pub(crate) fn edit_path(
    cmd: &str,
    path: &Path,
    edit: impl FnOnce(&mut Document, &Others) -> Result<String, String>,
) -> Result<String, String> {
    // the writers of one file queue: the lock is held from the read to the save
    let _lock = tfmd::lock(path)?;
    let mut doc = tfmd::load_path(cmd, path, None)?;
    if !doc.diagnostics.is_empty() {
        for d in &doc.diagnostics {
            eprintln!("{}:{}: {}", path.display(), d.line, d.message);
        }
        return Err(format!("{} has problems; nothing written", path.display()));
    }
    let world = World::load(cmd);
    world.warn_duplicates(cmd);
    let others = world.others(path, &doc);
    let msg = edit(&mut doc, &others)?;
    tfmd::save(path, &doc).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(msg)
}

pub const NEW_USAGE: &str = "usage: tf new <title>|--batch <title>... [--agent] [--first] [-t <tag>...] [-d <description>|-d -] [--after <id>...] [--before <id>...] [--cause <id>...] [--priority <level>] [-b] [-q|--bug|--job]
  The task goes to the end of its priority in its group, as in a queue: after the last open task that
  is as important or more, or after the last such task of the backlog with -b.
  --first   put it before the first task of its priority instead
  --priority
            high, medium or low (`tf priority`); without it none is set, and the task counts as medium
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
  --cause   the new task came from these tasks (`^id` chips): for a bug the one that caused it, for a
            question the one that left its case open. It orders nothing, and nothing waits for it
  -b        create it in the backlog ([backlog])
  --bug     its type is bug (the chip `!bug`): something that works wrong, worked root cause first
  -q        its type is question (`!question`): it is answered, not implemented
  --job     its type is job (`!job`): work that is done many times. It is open ([todo]) from the start, also
            without --agent, stands last in the file, and takes no -b and no --priority";

/// Whether a word is an option, known or not: `--word` or `-` and a letter, with no space in it.
/// An unknown one is an error: it must never end up in a title.
pub(crate) fn is_flag(s: &str) -> bool {
    let b = s.as_bytes();
    !s.contains(' ')
        && (s.starts_with("--") && b.len() > 2
            || b.len() > 1 && b[0] == b'-' && b[1].is_ascii_alphabetic())
}

const ONE_KIND: &str = "-q, --bug and --job do not combine";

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
        Cause,
        Priority,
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
            "--cause" => cur = In::Cause,
            "--priority" => cur = In::Priority,
            // a word of its own, as `--agent`: the title may come before or after it
            "--bug" | "--job" => {
                if n.kind.is_some() {
                    return Err(ONE_KIND.into());
                }
                n.kind = Some(match a.as_str() {
                    "--bug" => Kind::Bug,
                    _ => Kind::Job,
                });
            }
            "-b" => (n.pic, cur) = (Pic::Backlog, In::Nothing),
            "-q" => {
                if n.kind.is_some() {
                    return Err(ONE_KIND.into());
                }
                (n.kind, cur) = (Some(Kind::Question), In::Nothing);
            }
            s if is_flag(s) => return Err(format!("unknown option `{s}`")),
            s => match cur {
                In::Title => title.push(s),
                In::Tags => n.tags.push(s.to_string()),
                In::Desc => desc.push(s),
                In::Priority => {
                    let level = Priority::named(s)
                        .ok_or_else(|| format!("`{s}` is no priority: high, medium or low"))?;
                    (n.priority, cur) = (Some(level), In::Nothing);
                }
                In::After | In::Before | In::Cause => {
                    let id = s
                        .parse::<u64>()
                        .map_err(|_| format!("`{s}` is not a task id"))?;
                    match cur {
                        In::After => n.after.push(id),
                        In::Before => n.before.push(id),
                        _ => n.cause.push(id),
                    }
                }
                In::Nothing => return Err(format!("unexpected `{s}`")),
            },
        }
    }
    if title.is_empty() {
        return Err("the title is missing".into());
    }
    if cur == In::Priority {
        return Err("--priority needs high, medium or low".into());
    }
    if batch && !desc.is_empty() {
        return Err("--batch takes no description".into());
    }
    if n.kind == Some(Kind::Job) && (n.pic == Pic::Backlog || n.priority.is_some()) {
        return Err("--job takes no -b and no --priority".into());
    }
    // a job is never a draft
    if !agent && n.pic == Pic::Todo && n.kind != Some(Kind::Job) {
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

pub(crate) fn read_stdin() -> Result<String, String> {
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
    let agent = args.iter().any(|a| a == "--agent");
    if let Some(e) = titles
        .iter()
        .filter(|_| agent)
        .find_map(|t| check_title(t).err())
    {
        return fail(&format!("tf new: {e}"));
    }
    let mut made = String::new();
    let code = edit_file("new", |doc, others| {
        let ids = new_tasks(doc, &titles, &n, unix_now(), others)?;
        let ids: Vec<String> = ids.iter().map(u64::to_string).collect();
        made = ids.join(" ");
        Ok(format!("created {made}"))
    });
    if code == ExitCode::SUCCESS {
        if let Some(session) = session::attach(&made) {
            println!(
                "attached to the session {session}, which ended: the owner starts its planning"
            );
        }
    }
    // the agent compares the task with what its tags mean; the owner knows what they typed
    if code == ExitCode::SUCCESS && args.iter().any(|a| a == "--agent") {
        tags::remind(&n.tags);
    }
    code
}

pub const PREPARE_USAGE: &str = "usage: tf prepare <task_id> --title <title> [-d <description>|-d -] [-t <tag>...] [--after <id>...] [--before <id>...] [--cause <id>...] [--bug|-q|--task] [--to todo|backlog|rip] [--why <text>] [--long]
  Prepares a draft ([draft]), brings a task of the backlog ([backlog]) up to date or reworks an open
  task ([todo]): its title and description are written anew, and the cli keeps the original ones in an `A:` note of the task. A
  draft becomes an open task ([todo]) and keeps its place in the file. A task of the backlog stays
  there, or goes where --to says; an open task stays open, in its place. The id, the priority, the projects, the tags, the links and the
  notes stay. Any other task is refused.
  --title   the new title, one line of at most 50 characters; required
  --long    the title is one the owner typed: it may be longer; an agent never passes it
  -d        the new description (markdown); `-d -` reads it from stdin; without it the one of the
            draft stays
  -t, --after, --before, --cause
            the first tags and links, both ways (what blocks it, what it blocks), and where it
            came from, as in `tf new`
  --bug     its type is bug (`!bug`)
  -q        its type is question (`!question`)
  --task    it is a plain task, whatever type it had
            without any of the three the task keeps the type it has
  --to      where a task of the backlog goes: todo, backlog (it stays, as without --to) or rip
            (cancelled); a draft and an open task take todo only
  --why     why it is cancelled, for a note; with `--to rip` only";

/// What `tf prepare` is asked for: the id, the title, the options, the status and the reason.
type Prepared = (u64, String, NewTask, Option<State>, String);

/// Takes the option `name` and the one word after it out of `args`.
fn take_option(args: &mut Vec<String>, name: &str) -> Result<Option<String>, String> {
    let Some(at) = args.iter().position(|a| a == name) else {
        return Ok(None);
    };
    if at + 1 >= args.len() || is_flag(&args[at + 1]) {
        return Err(format!("{name} needs a value"));
    }
    Ok(args.drain(at..at + 2).nth(1))
}

/// The arguments of `tf prepare`. `--to` and `--why` are its own, the other options the ones of `tf new`.
fn parse_prepare(
    args: &[String],
    stdin: impl FnOnce() -> Result<String, String>,
) -> Result<Prepared, String> {
    let mut args = args.to_vec();
    let to = match take_option(&mut args, "--to")?.as_deref() {
        None => None,
        Some("todo") => Some(State::Todo),
        Some("backlog") => Some(State::Backlog),
        Some("rip") => Some(State::Rip),
        Some(x) => return Err(format!("--to is todo, backlog or rip, not `{x}`")),
    };
    let why = take_option(&mut args, "--why")?.unwrap_or_default();
    if !why.is_empty() && to != Some(State::Rip) {
        return Err("--why goes with `--to rip`".into());
    }
    let long = args.iter().position(|a| a == "--long");
    if let Some(at) = long {
        args.remove(at);
    }
    let plain = args.iter().position(|a| a == "--task");
    if let Some(at) = plain {
        args.remove(at);
    }
    let (first, rest) = args.split_first().ok_or("the task id is missing")?;
    let id = first
        .parse::<u64>()
        .map_err(|_| format!("`{first}` is not a task id"))?;
    if let Some(a) = rest.first().filter(|a| !is_flag(a)) {
        return Err(format!("unexpected `{a}`"));
    }
    if let Some(a) = rest.iter().find(|a| {
        matches!(
            a.as_str(),
            "--agent" | "--batch" | "--first" | "--priority" | "-b" | "--job"
        )
    }) {
        return Err(format!("unknown option `{a}`"));
    }
    // `tf new` takes its title from the words before the options: they are put there
    let at = rest
        .iter()
        .position(|a| a == "--title")
        .ok_or("--title is missing")?;
    let words = rest[at + 1..].iter().take_while(|a| !is_flag(a)).count();
    let mut options = rest.to_vec();
    let mut new: Vec<String> = options.drain(at..=at + words).skip(1).collect();
    if new.is_empty() {
        return Err("the title is missing".into());
    }
    new.push("--agent".into());
    new.extend(options);
    let (titles, mut n) = parse_new(&new, stdin)?;
    if long.is_none() {
        titles.iter().try_for_each(|t| check_title(t))?;
    }
    if plain.is_some() && n.kind.replace(Kind::Task).is_some() {
        return Err("-q, --bug and --task do not combine".into());
    }
    Ok((id, titles.join(" "), n, to, why))
}

pub fn run_prepare(args: &[String]) -> ExitCode {
    let (id, title, n, to, why) = match parse_prepare(args, read_stdin) {
        Ok(x) => x,
        Err(e) => return fail(&format!("tf prepare: {e}\n{PREPARE_USAGE}")),
    };
    let code = edit_file("prepare", |doc, others| {
        prepare_to(doc, id, &title, &n, (to, &why), others)?;
        Ok(format!("prepared {id}"))
    });
    if code == ExitCode::SUCCESS {
        tags::remind(&n.tags);
    }
    code
}

pub const EDIT_USAGE: &str = "usage: tf edit <task_id> [--title <title>] [-d <description>|-d -]
  Writes the title or the description of a draft ([draft]) or of a task of the backlog ([backlog])
  anew, as its owner wants it. The rest of the task stays, its status and its place too, and the old
  words are not kept: `tf prepare` is the command that keeps them. Any other task is refused.
  --title   the new title, one line
  -d        the new description (markdown); `-d -` reads it from stdin; an empty one takes it off";

/// What `tf edit` is asked for: the id, the title and the description.
type Edited = (u64, Option<String>, Option<String>);

fn parse_edit(
    args: &[String],
    stdin: impl FnOnce() -> Result<String, String>,
) -> Result<Edited, String> {
    let (first, rest) = args.split_first().ok_or("the task id is missing")?;
    let id = first
        .parse()
        .map_err(|_| format!("`{first}` is not a task id"))?;
    let (mut title, mut desc): (Option<Vec<&str>>, Option<Vec<&str>>) = (None, None);
    let mut in_title = true;
    for a in rest {
        match a.as_str() {
            "--title" => (title, in_title) = (Some(vec![]), true),
            "-d" => (desc, in_title) = (Some(vec![]), false),
            s if is_flag(s) => return Err(format!("unknown option `{s}`")),
            s => {
                let of = if in_title { &mut title } else { &mut desc };
                of.as_mut().ok_or(format!("unexpected `{s}`"))?.push(s);
            }
        }
    }
    if title.is_none() && desc.is_none() {
        return Err("--title or -d is missing".into());
    }
    let desc = match desc {
        Some(d) if d == ["-"] => Some(stdin()?),
        d => d.map(|d| d.join(" ")),
    };
    Ok((id, title.map(|t| t.join(" ")), desc))
}

pub fn run_edit(args: &[String]) -> ExitCode {
    let (id, title, desc) = match parse_edit(args, read_stdin) {
        Ok(x) => x,
        Err(e) => return fail(&format!("tf edit: {e}\n{EDIT_USAGE}")),
    };
    edit_file("edit", |doc, others| {
        edit(doc, id, title.as_deref(), desc.as_deref(), others)?;
        Ok(format!("edited {id}"))
    })
}

pub const TYPE_USAGE: &str = "usage: tf type task|bug|question <task_id>...
  Sets the type of the tasks, the chip after the id: `!bug`, `!question`, or none for a plain task.
  It works in any status, also on a closed task, and moves nothing: the status and the type are
  separate, and no status command changes the type. A job is refused.";

pub fn run_type(args: &[String]) -> ExitCode {
    let kind = args.first().and_then(|a| Kind::named(a));
    let ids: Option<Vec<u64>> = args.iter().skip(1).map(|a| a.parse().ok()).collect();
    let (Some(kind), Some(ids)) = (kind, ids.filter(|i| !i.is_empty())) else {
        return fail(TYPE_USAGE);
    };
    edit_file("type", |doc, others| {
        set_kind(doc, &ids, kind, others)?;
        let ids: Vec<String> = ids.iter().map(u64::to_string).collect();
        Ok(format!("{}: {}", kind.name(), ids.join(" ")))
    })
}

pub const PRIORITY_USAGE: &str = "usage: tf priority high|medium|low|none <task_id>...
  Sets the priority of the tasks, the chip after the type: `+high`, `+medium`, `+low`, or none. A task
  with none counts as medium. An open task and one of the backlog move after the last task of that
  priority, so that the file stays the order of the work: `tf 1` takes what stands first. A task whose
  level does not change keeps its place, and so does a closed one. A job is refused.";

pub fn run_priority(args: &[String]) -> ExitCode {
    let level = args.first().map(String::as_str).unwrap_or("");
    let to = Priority::named(level);
    let ids: Option<Vec<u64>> = args.iter().skip(1).map(|a| a.parse().ok()).collect();
    let ids = ids.filter(|i| !i.is_empty() && (to.is_some() || level == "none"));
    let Some(ids) = ids else {
        return fail(PRIORITY_USAGE);
    };
    edit_file("priority", |doc, others| {
        set_priority(doc, &ids, to, others)?;
        let ids: Vec<String> = ids.iter().map(u64::to_string).collect();
        Ok(format!("{level}: {}", ids.join(" ")))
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
        "## [todo] a\n`1`\n\n## [todo] q\n`2` `!question`\n\n## [backlog] b\n`3`\n\n## [done] old\n`4`\n\n## [todo] j\n`5` `!job`\n";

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
    fn a_new_job_is_open_last_in_the_file_and_never_a_draft() {
        let a = |s: &str| {
            let words: Vec<String> = s.split(' ').map(String::from).collect();
            parse_new(&words, || Ok(String::new()))
        };
        for words in ["x --job", "x --job --agent"] {
            let (titles, n) = a(words).unwrap();
            assert_eq!((n.kind, n.pic), (Some(Kind::Job), Pic::Todo));
            let mut d = Document::parse(DOC);
            let id = new_task(&mut d, &titles[0], &n, 100, &Others::default()).unwrap();
            assert_eq!(order(&d), [1, 2, 3, 4, 5, id]);
            assert_eq!(lines(&d, id), ["## [todo] x", "`100` `!job`"]);
        }
        for bad in [
            "x --job --bug",
            "x --job -q",
            "x -q --job",
            "x --job -b",
            "x --job --priority high",
        ] {
            assert!(a(bad).is_err(), "{bad}");
        }
        let args: Vec<String> = ["1", "--title", "a", "--job"].map(String::from).into();
        assert!(parse_prepare(&args, || Ok(String::new())).is_err());
    }

    #[test]
    fn the_title_of_an_agent_has_fifty_characters_at_most() {
        let fits = "é".repeat(TITLE);
        let long = format!("{fits}x");
        assert!(check_title(&fits).is_ok());
        assert!(check_title(&long).unwrap_err().contains("51 characters"));
        let args = |title: &str, more: &[&str]| -> Vec<String> {
            let all = ["1", "--title", title]
                .into_iter()
                .chain(more.iter().copied());
            all.map(String::from).collect()
        };
        let no = || Ok(String::new());
        assert!(parse_prepare(&args(&fits, &[]), no).is_ok());
        assert!(parse_prepare(&args(&long, &[]), no).is_err());
        // the owner typed it on the page
        assert_eq!(
            parse_prepare(&args(&long, &["--long"]), no).unwrap().1,
            long
        );
        for (title, end, cut) in [
            (fits.as_str(), "", fits.as_str()),
            (long.as_str(), "", fits.as_str()),
            (
                "what should happen to the next queued plans of a project when it fails?",
                "…",
                "what should happen to the next queued plans of a…",
            ),
            (
                "the page of a session draws the title of `tf live --serve` wrong",
                "",
                "the page of a session draws the title of tf live",
            ),
        ] {
            assert_eq!(fit_title(title, end), cut);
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
        assert_eq!(d.tasks[0].lines[..2], ["## [todo] q", "`2` `!question`"]);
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
            kind: Some(Kind::Question),
            ..NewTask::default()
        };
        let (bid, qid) = (
            new_task(&mut d, "b", &b, 100, &Others::default()).unwrap(),
            new_task(&mut d, "q", &q, 100, &Others::default()).unwrap(),
        );
        assert_eq!(order(&d), [1, 2, qid, 3, bid, 4, 5]);
        assert_eq!(lines(&d, qid)[..2], ["## [todo] q", "`101` `!question`"]);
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
        // the type is not the status: a question of an owner is a draft too
        for (line, pic, kind) in [
            ("t -q", Pic::Draft, Kind::Question),
            ("t --bug", Pic::Draft, Kind::Bug),
            ("t --agent --bug", Pic::Todo, Kind::Bug),
            ("t -b --bug", Pic::Backlog, Kind::Bug),
        ] {
            let n = parse_new(&args(line), none).unwrap().1;
            assert_eq!((n.pic, n.kind.unwrap_or_default()), (pic, kind), "{line}");
        }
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
    fn the_priority_is_the_place_in_the_file() {
        let none = Others::default();
        let mut d = Document::parse("");
        let mut add = |id: u64, priority: Option<Priority>, first: bool, pic: Pic| {
            let n = NewTask {
                priority,
                first,
                pic,
                ..NewTask::default()
            };
            new_task(&mut d, "x", &n, id, &none).unwrap();
            order(&d)
        };
        use Priority::{High, Low, Medium};
        add(1, None, false, Pic::Todo);
        add(2, Some(Low), false, Pic::Todo);
        // none set goes with the medium ones, before the low
        assert_eq!(add(3, None, false, Pic::Todo), [1, 3, 2]);
        assert_eq!(add(4, Some(High), false, Pic::Draft), [4, 1, 3, 2]);
        // the first of its priority passes no high one
        assert_eq!(add(5, Some(Medium), true, Pic::Todo), [4, 5, 1, 3, 2]);
        assert_eq!(add(6, Some(High), false, Pic::Backlog), [4, 5, 1, 3, 2, 6]);
        assert_eq!(add(7, None, false, Pic::Backlog), [4, 5, 1, 3, 2, 6, 7]);

        let mut set = |ids: &[u64], to| {
            set_priority(&mut d, ids, to, &none).unwrap();
            order(&d)
        };
        assert_eq!(set(&[2, 3], Some(High)), [4, 2, 3, 5, 1, 6, 7]);
        // it counts as it did: it keeps its place
        assert_eq!(set(&[5], None), [4, 2, 3, 5, 1, 6, 7]);
        assert_eq!(set(&[4], Some(Low)), [2, 3, 5, 1, 4, 6, 7]);
        // a task of the backlog stays there
        assert_eq!(set(&[7], Some(High)), [2, 3, 5, 1, 4, 6, 7]);
        assert_eq!(lines(&d, 7)[1], "`7` `+high`");
        // back from the backlog it goes to its priority
        let by = Closing::default;
        set_state(&mut d, &[7], State::Todo, &none, by()).unwrap();
        assert_eq!(order(&d), [2, 3, 7, 5, 1, 4, 6]);
        // a closed task keeps its chip, and gets another with no move
        set_state(&mut d, &[2, 3], State::Done, &none, by()).unwrap();
        assert_eq!(order(&d), [7, 5, 1, 4, 6, 3, 2]);
        set_priority(&mut d, &[2], Some(Low), &none).unwrap();
        assert_eq!(order(&d), [7, 5, 1, 4, 6, 3, 2]);
        assert_eq!(lines(&d, 2)[1], "`2` `+low`");
        assert!(Document::parse(&d.render()).diagnostics.is_empty());
    }

    #[test]
    fn the_priority_chip_stands_after_the_type_and_a_draft_keeps_it() {
        let none = Others::default();
        let mut d =
            Document::parse("## [draft] raw\n`1` `!bug` `cli`\n\n## [todo] j\n`2` `!job`\n");
        set_priority(&mut d, &[1], Some(Priority::High), &none).unwrap();
        assert_eq!(lines(&d, 1)[1], "`1` `!bug` `+high` `cli`");
        set_kind(&mut d, &[1], Kind::Question, &none).unwrap();
        assert_eq!(lines(&d, 1)[1], "`1` `!question` `+high` `cli`");
        prepare(&mut d, 1, "clear", &NewTask::default(), &none).unwrap();
        assert_eq!(lines(&d, 1)[1], "`1` `!question` `+high` `cli`");
        set_priority(&mut d, &[1], None, &none).unwrap();
        assert_eq!(lines(&d, 1)[1], "`1` `!question` `cli`");
        let job = set_priority(&mut d, &[2], Some(Priority::Low), &none);
        assert!(job.unwrap_err().contains("job"));
        for (chips, says) in [("`+high` `+low`", "second"), ("`+urgent`", "unknown")] {
            let d = Document::parse(&format!("## [todo] a\n`1` {chips}\n"));
            assert!(d.diagnostics[0].message.contains(says), "{chips}");
        }
        assert!(check_tag("+high").is_err());
        let a = |s: &str| s.split(' ').map(str::to_string).collect::<Vec<_>>();
        let no = || Ok(String::new());
        let (title, n) = parse_new(&a("a b --priority low -t cli"), no).unwrap();
        assert_eq!(
            (title[0].as_str(), n.priority),
            ("a b", Some(Priority::Low))
        );
        assert!(parse_new(&a("a --priority"), no).is_err());
        assert!(parse_new(&a("a --priority soon"), no).is_err());
        assert!(parse_prepare(&a("1 --title a --priority low"), no).is_err());
    }

    #[test]
    fn the_type_outlives_every_status() {
        let mut d = Document::parse(DOC);
        let bug = NewTask {
            kind: Some(Kind::Bug),
            tags: vec!["cli".into()],
            ..first()
        };
        let id = new_task(&mut d, "it breaks", &bug, 100, &Others::default()).unwrap();
        assert_eq!(order(&d), [id, 1, 2, 3, 4, 5]);
        let mut go = |state: State| {
            let by = Closing {
                session: Some(SESSION),
                commits: &[],
            };
            set_state(&mut d, &[id], state, &Others::default(), by).unwrap();
            // the file reads back as it was written
            let again = Document::parse(&d.render());
            assert!(again.diagnostics.is_empty(), "{:?}", again.diagnostics);
            let t = &again.tasks[again.find(id).unwrap()];
            assert_eq!((t.kind, t.tags.len()), (Kind::Bug, 1), "{state:?}");
            t.lines[..2].join("\n")
        };
        assert_eq!(go(State::Done), "## [done] it breaks\n`100` `!bug` `cli`\\");
        assert_eq!(go(State::Todo), "## [todo] it breaks\n`100` `!bug` `cli`");
        assert_eq!(go(State::Rip), "## [rip] ~~it breaks~~\n`100` `!bug` `cli`");
        let back = "## [backlog] it breaks\n`100` `!bug` `cli`";
        assert_eq!(go(State::Backlog), back);
    }

    #[test]
    fn the_type_is_set_in_any_status_and_moves_nothing() {
        let none = Others::default();
        let mut d = Document::parse(DOC);
        // 4 is done, 2 is a question
        set_kind(&mut d, &[4, 2, 3], Kind::Bug, &none).unwrap();
        assert_eq!(order(&d), [1, 2, 3, 4, 5]);
        assert_eq!(lines(&d, 4), ["## [done] old", "`4` `!bug`"]);
        assert_eq!(lines(&d, 2), ["## [todo] q", "`2` `!bug`"]);
        set_kind(&mut d, &[2], Kind::Task, &none).unwrap();
        assert_eq!(lines(&d, 2), ["## [todo] q", "`2`"]);
        // with more chips on the line, and lines after it
        let mut e = Document::parse("## [todo] a\n`1` `x`\\\n`/p`\n\nThe `1`.\n");
        set_kind(&mut e, &[1], Kind::Question, &none).unwrap();
        let want = "## [todo] a\n`1` `!question` `x`\\\n`/p`\n\nThe `1`.\n";
        assert_eq!(e.render(), want);
        // a job is no other type and no task becomes one; nothing is written on an error
        let was = d.render();
        assert!(set_kind(&mut d, &[1, 5], Kind::Bug, &none).is_err());
        assert!(set_kind(&mut d, &[1], Kind::Job, &none).is_err());
        assert!(set_kind(&mut d, &[9], Kind::Bug, &none).is_err());
        assert_eq!(d.render(), was);
        assert!(check_tag("!bug").is_err() && check_tag("bug").is_ok());
    }

    #[test]
    fn a_job_blocks_nothing() {
        let mut d = Document::parse("## [todo] a\n`1`\\\n`<5`\n\n## [todo] j\n`5` `!job`\n");
        let by = Closing::default();
        set_state(&mut d, &[1], State::Done, &Others::default(), by).unwrap();
        assert_eq!(order(&d), [1, 5]);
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
        prepare(&mut d, 2, "fix the thing", &n, &Others::default()).unwrap();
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
            kind: Some(Kind::Bug),
            ..NewTask::default()
        };
        let mut d = Document::parse("## [draft] x\n`1`\n\nBody.\n");
        prepare(&mut d, 1, "y", &bug, &Others::default()).unwrap();
        let task = &d.tasks[0];
        assert_eq!(
            (task.pic, task.kind, task.description()),
            (Some(Pic::Todo), Kind::Bug, "Body.".into())
        );
        // a draft that has a type keeps it, unless the plan says another
        let src = "## [draft] x\n`1` `!bug` `cli`\n";
        for (kind, line) in [
            (None, "`1` `!bug` `cli`"),
            (Some(Kind::Task), "`1` `cli`"),
            (Some(Kind::Question), "`1` `!question` `cli`"),
        ] {
            let mut d = Document::parse(src);
            let n = NewTask {
                kind,
                ..NewTask::default()
            };
            prepare(&mut d, 1, "y", &n, &Others::default()).unwrap();
            assert_eq!(d.tasks[0].lines[..2], ["## [todo] y", line]);
        }
        let mut d = Document::parse("## [draft] x\n`1`\n\nBody.\n");
        prepare(&mut d, 1, "y", &bug, &Others::default()).unwrap();
        let task = &d.tasks[0];
        assert_eq!(task.notes(), [('A', "Original wording: x".to_string())]);
        // the note has what was replaced only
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
            prepare(&mut d, 1, "x", &desc, &Others::default()).unwrap();
            let task = &d.tasks[0];
            assert_eq!(task.lines[0], "## [todo] x");
            assert_eq!(task.description(), "New.");
            let have: Vec<String> = task.notes().into_iter().map(|n| n.1).collect();
            assert_eq!(have, notes);
        }
    }

    #[test]
    fn a_task_of_the_backlog_is_prepared_and_goes_where_it_is_told() {
        let src = "## [todo] a\n`1`\n\n## [backlog] old\n`2` `!bug` `cli`\n\nBody.\n\n## [backlog] c\n`3`\n\n## [done] d\n`4`\n";
        let n = NewTask {
            tags: vec!["live".into()],
            desc: "New.".into(),
            after: vec![4],
            ..NewTask::default()
        };
        let run = |to, why: &str| {
            let mut d = Document::parse(src);
            prepare_to(&mut d, 2, "new", &n, (to, why), &Others::default()).unwrap();
            assert!(Document::parse(&d.render()).diagnostics.is_empty());
            d
        };
        let words = "Original wording: old\n\nBody.".to_string();
        for (to, order_of, head) in [
            (None, [1, 2, 3, 4], "## [backlog] new"),
            (Some(State::Backlog), [1, 2, 3, 4], "## [backlog] new"),
            (Some(State::Todo), [1, 2, 3, 4], "## [todo] new"),
            (Some(State::Rip), [1, 3, 2, 4], "## [rip] ~~new~~"),
        ] {
            let d = run(to, "");
            assert_eq!(order(&d), order_of);
            assert_eq!(
                lines(&d, 2)[..3],
                [head, "`2` `!bug` `cli` `live`\\", "`<4`"]
            );
            let task = &d.tasks[d.find(2).unwrap()];
            assert_eq!(task.description(), "New.");
            assert_eq!(task.notes(), [('A', words.clone())]);
        }
        let d = run(Some(State::Rip), "nobody  needs it");
        let task = &d.tasks[d.find(2).unwrap()];
        let why = ('A', "Rip at the grooming: nobody needs it".to_string());
        assert_eq!(task.notes(), [('A', words), why]);
        // a text that is the same is no original
        let same = NewTask {
            desc: "Body.".into(),
            ..NewTask::default()
        };
        let mut d = Document::parse(src);
        prepare_to(&mut d, 2, "old", &same, (None, ""), &Others::default()).unwrap();
        assert_eq!(d.render(), Document::parse(src).render());
        // a draft has one way to go
        let mut d = Document::parse("## [draft] x\n`1`\n");
        let to = (Some(State::Rip), "");
        assert!(prepare_to(&mut d, 1, "y", &n, to, &Others::default()).is_err());
        let one = NewTask::default();
        let to = (Some(State::Todo), "");
        prepare_to(&mut d, 1, "y", &one, to, &Others::default()).unwrap();
        assert_eq!(d.tasks[0].lines[0], "## [todo] y");
    }

    #[test]
    fn an_open_task_is_prepared_again_in_its_place_and_a_job_is_not() {
        let src = "## [todo] a\n`1`\n\n## [todo] b\n`2` `!bug`\\\n`<1`\n\nBody.\n\n## [todo] c\n`3`\n\n## [todo] j\n`4` `!job`\n";
        let mut d = Document::parse(src);
        let none = Others::default();
        let n = NewTask {
            desc: "Better.".into(),
            tags: vec!["x".into()],
            ..NewTask::default()
        };
        let mut run = |id, to| prepare_to(&mut d, id, "b", &n, (to, ""), &none);
        assert!(run(2, Some(State::Backlog))
            .unwrap_err()
            .contains("stays one"));
        assert!(run(4, None).unwrap_err().contains("is no draft"));
        run(2, Some(State::Todo)).unwrap();
        assert_eq!(order(&d), [1, 2, 3, 4]);
        let text = d.render();
        let want = "## [todo] b\n`2` `!bug` `x`\\\n`<1`\n\nBetter.\n\n<details><summary>A</summary>\n\nA: Wording before it was groomed again: Body.\n\n</details>\n";
        assert!(text.contains(want), "{text}");
        // the same words again: no other note
        prepare_to(&mut d, 2, "b", &n, (None, ""), &none).unwrap();
        assert_eq!(d.render(), text);
    }

    #[test]
    fn the_owner_edits_a_draft_and_a_task_of_the_backlog_and_no_other() {
        let src = "## [draft] a\n`1` `!bug` `+high` `x`\\\n`<3`\n\nBody.\n\n<details><summary>A</summary>\n\nA: note\n\n</details>\n\n## [todo] t\n`2`\n\n## [backlog] b\n`3`\n\n## [done] d\n`4`\n\n## [todo] j\n`5` `!job`\n";
        let mut d = Document::parse(src);
        let none = Others::default();
        for id in [2, 4, 5] {
            let e = edit(&mut d, id, Some("x"), None, &none).unwrap_err();
            assert!(e.contains("is no draft"), "{e}");
        }
        assert!(edit(&mut d, 1, Some(" "), None, &none).is_err());
        assert!(edit(&mut d, 9, Some("x"), None, &none).is_err());
        assert_eq!(d.render(), src);
        edit(&mut d, 1, Some("new"), None, &none).unwrap();
        assert_eq!(d.render(), src.replace("[draft] a", "[draft] new"));
        edit(&mut d, 1, None, Some("* one\n* two"), &none).unwrap();
        let want = src.replace("[draft] a", "[draft] new");
        assert_eq!(d.render(), want.replace("Body.", "* one\n* two"));
        edit(&mut d, 1, None, Some(""), &none).unwrap();
        assert_eq!(d.render(), want.replace("Body.\n\n", ""));
        edit(&mut d, 3, Some("b2"), Some("Text."), &none).unwrap();
        assert!(d
            .render()
            .contains("## [backlog] b2\n`3`\n\nText.\n\n## [done]"));
    }

    #[test]
    fn arguments_of_edit() {
        let run = |a: &[&str]| {
            let a: Vec<String> = a.iter().map(|s| s.to_string()).collect();
            parse_edit(&a, || Ok("typed".into()))
        };
        let some = |s: &str| Some(s.to_string());
        assert_eq!(
            run(&["5", "--title", "a b", "c"]),
            Ok((5, some("a b c"), None))
        );
        assert_eq!(run(&["5", "-d", "-"]), Ok((5, None, some("typed"))));
        assert_eq!(run(&["5", "-d", ""]), Ok((5, None, some(""))));
        for bad in [
            &[][..],
            &["x", "-d", "a"],
            &["5"],
            &["5", "a"],
            &["5", "-t", "a"],
        ] {
            assert!(run(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn a_long_original_is_wrapped_inside_the_width() {
        let long = "word ".repeat(60);
        let mut d = Document::parse(&format!("## [draft] {long}\n`1`\n"));
        prepare(&mut d, 1, "short", &NewTask::default(), &Others::default()).unwrap();
        let all = &d.tasks[0].lines;
        assert!(all.iter().all(|l| l.chars().count() <= WIDTH), "{all:?}");
        let note = d.tasks[0].notes()[0].1.replace('\n', " ");
        assert_eq!(note, format!("Original wording: {}", long.trim()));
    }

    #[test]
    fn prepare_takes_no_open_task_and_changes_nothing_on_an_error() {
        let src = "## [todo] a\n`1`\\\n`>2`\n\n## [draft] b\n`2`\n";
        let mut d = Document::parse(src);
        let none = NewTask::default();
        let mut run = |id, title: &str, n: &NewTask| {
            let e = prepare(&mut d, id, title, n, &Others::default()).unwrap_err();
            assert_eq!(d.render(), Document::parse(src).render());
            e
        };
        assert!(run(1, "x", &none).contains("is no draft"));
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
    fn a_cause_is_written_last_kept_checked_and_never_waited_for() {
        let mut d =
            Document::parse("## [todo] a\n`1`\n\n## [draft] b\n`2`\\\n`^1`\n\n## [todo] c\n`3`\n");
        let none = Others::default();
        let n = NewTask {
            after: vec![3],
            cause: vec![1, 3],
            ..NewTask::default()
        };
        prepare(&mut d, 2, "b", &n, &none).unwrap();
        let text = d.render();
        assert!(text.contains("`2`\\\n`<3` `^1` `^3`\n"), "{text}");
        let id = new_answered(&mut d, "q", "", "a", &[2], vec![1], 50, &none).unwrap();
        let text = d.render();
        assert!(text.contains("`2`\\\n`<3` `<50` `^1` `^3`\n"), "{text}");
        assert!(text.contains("`50` `!question`\\\n`^1`\n"), "{text}");
        assert_eq!(id, 50);
        let unknown = NewTask {
            cause: vec![9],
            ..NewTask::default()
        };
        let e = new_task(&mut d, "x", &unknown, 60, &none).unwrap_err();
        assert!(e.contains("no task with id 9"), "{e}");
        // 1 is open, and closes nothing off
        let bug = NewTask {
            cause: vec![1],
            ..NewTask::default()
        };
        let bug = new_task(&mut d, "x", &bug, 70, &none).unwrap();
        set_state(&mut d, &[bug], State::Done, &none, Closing::default()).unwrap();
        assert!(check_tag("^1").is_err());
    }

    #[test]
    fn arguments_of_prepare() {
        let none = || Err("no stdin".to_string());
        let (id, title, n, ..) = parse_prepare(
            &args("7 -t a b --title new words --after 3 --cause 4 5 --bug"),
            none,
        )
        .unwrap();
        assert_eq!(
            (id, title.as_str(), n.kind),
            (7, "new words", Some(Kind::Bug))
        );
        assert_eq!(n.cause, [4, 5]);
        assert_eq!(
            (n.tags, n.after),
            (vec!["a".to_string(), "b".into()], vec![3])
        );
        assert_eq!(
            parse_prepare(&args("7 --title t"), none).unwrap().2.pic,
            Pic::Todo
        );
        for bad in [
            "",
            "x --title t",
            "7",
            "7 --title",
            "7 t",
            "7 --title t --first",
            "7 -d text",
            "7 z --title t",
            "7 --title t --to done",
            "7 --title t --to",
            "7 --title t --why no",
        ] {
            assert!(parse_prepare(&args(bad), none).is_err(), "{bad}");
        }
        let plain = parse_prepare(&args("7 --task --title x -t cli"), none).unwrap();
        assert_eq!((plain.1.as_str(), plain.2.kind), ("x", Some(Kind::Task)));
        assert!(parse_prepare(&args("7 --title x --task --bug"), none).is_err());
        let all: Vec<String> = ["7", "--to", "rip", "--why", "it is gone", "--title", "t"]
            .map(String::from)
            .into();
        let (id, title, _, to, why) = parse_prepare(&all, none).unwrap();
        assert_eq!((id, title.as_str(), to), (7, "t", Some(State::Rip)));
        assert_eq!(why, "it is gone");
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
        assert!(parse_new(&args("t --bug -q"), none).is_err());
        assert!(parse_new(&args("t -q --bug"), none).is_err());
        let (_, n) = parse_new(&args("t -d -"), || Ok("from\nstdin".into())).unwrap();
        assert_eq!(n.desc, "from\nstdin");
    }
}
