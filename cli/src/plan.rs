//! The plan of a session while the agent is in plan mode, and `tf plan`: the agent proposes the
//! tasks it derives and asks questions, the owner declines, edits and answers on the page, and
//! nothing touches `tf.md` until the plan is approved. Then `tf plan commit` writes the proposals
//! that stand and the answers in one batch, under the lock of the file (`tfmd::lock`).
//!
//! The plan lives in the memory of the server only (`ui::State::plans`): never in `.tf.db`,
//! never in a file. A restart of the server loses the plan in progress and the agent proposes it
//! again; `tf.md` is the only place that holds a task.

use crate::session;
use crate::task::{self, NewTask};
use crate::tfmd::parser::{Kind, Pic};
use std::process::ExitCode;

pub const USAGE: &str =
    "usage: tf plan add <session> <title> [-t <tag>...] [--after <id|pN>...] [-d <text>|-d -]
       tf plan prepare <session> <task_id> --title <title> [-d <text>|-d -] [-t <tag>...] [--after <id|pN>...] [--before <id|pN>...] [--cause <id|pN>...] [--bug|-q]
       tf plan list <session>
       tf plan answers <session>
       tf plan guess <session>
       tf plan groomed <session>
       tf plan changes <since>
       tf plan commit <session>
       tf plan discard <session>
       tf plan show <session>
       tf plan check <file>|-
  While the agent is in plan mode nothing is written to tf.md. add proposes a task: it shows on the
  page in the session, where the owner declines or edits it. It returns a key
  (`p1`); --after may name a proposal of the same plan by its key. The questions of the plan are
  the ones the model asks with its own tool, with options (`tf hook`); they have the keys `q1`,
  `q2`. <session> is `-`: the session of the Claude Code conversation the command runs in, also before
  `tf session start`; or its number.
  prepare   propose how a draft ([draft]) is reworked, with the options of `tf prepare`: the page draws
            it so at once, in the tree of its links; sent again for the same draft it replaces the
            proposal. tf.md has it after the commit only
  list      the proposals and the questions of the plan
  answers   the questions, one per line: key, question, answer (empty while unanswered)
  guess     the tags and the links a small model guessed for the tasks of the session before its planning,
            a line per task: id, guess. It waits a moment for a call that still runs, and prints nothing
            when there is none. A hint to check against the tasks, never the mapping itself
  groomed   what the grooming made of each draft of the session, the first step of its planning: the title,
            the type, the tags, the links, why, what is open, and the description. It waits for the ones that
            are still groomed, at most a minute. The plan has these reworks already: check them, and send
            `prepare` only for what you change. Prints nothing when there is no draft
  changes   print the number of the last commit of any project and, in the next line, the ids of
            the tasks that commits of this project wrote since the number <since> (0: all);
            an agent runs it before it ends a plan and after an approval, to see what others wrote
  commit    the plan is approved: the proposals that stand are written to tf.md in one batch under
            the lock of the file, in order, the drafts are prepared (`tf prepare`), and every question
            the owner answered becomes a closed question task (`[done]` `!question`, the answer as its
            `C:` note), with the tags of the tasks it is about, which it blocks: the one its text names
            by key or id, else every open task of the session, else the first new task. A `^<id>` in its text (`(from ^123)`)
            is the task that left its case open: the question is caused by it (`^123`), and with none
            by the task being planned; the plan is then gone
  discard   forget the plan without writing anything
  show      print a plan the owner saved (`save as plan` on the page): its tasks, then its text. When
            a task was changed since, it says which and fails: the plan is outdated
  check     whether the plan in the file (`-`: stdin) may be queued: its `## End` says so in the line
            `Queue: yes` or `Queue: no, <reason>`. Only a plan whose end merges may be: at its end the work is in
            the default branch, that branch is checked out and nothing is uncommitted. Else it prints why
            and fails. The queue makes the same check. It needs no ui
  With no ui running the commands print nothing and succeed; only commit and show say so and
  fail: commit writes nothing, and the agent writes the tasks with `tf new`.";

/// The first id of what is not a task: a proposal, a question. A task
/// id is a unix time, far below it, and every number up to twice this one is exact in the
/// JavaScript of the page.
pub const TRANSIENT: u64 = 1 << 52;
/// The ids one plan has: its proposals and its questions.
const SPAN: u64 = 1 << 12;

/// The first id of the cards of the plan `n`.
fn first_card(n: u64) -> u64 {
    TRANSIENT + n * SPAN
}

/// A task the agent proposes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proposal {
    pub key: String,
    pub title: String,
    pub tags: Vec<String>,
    /// The tasks that block it: an id, or the key of an earlier proposal.
    pub after: Vec<String>,
    pub desc: String,
    pub declined: bool,
}

/// How the agent wants to rework a draft: what `tf prepare` writes at the commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rework {
    /// The draft, a task of `tf.md`.
    pub id: u64,
    pub title: String,
    /// The tags and the links to add; a link is an id or the key of a proposal.
    pub tags: Vec<String>,
    pub after: Vec<String>,
    pub before: Vec<String>,
    /// The tasks it came from.
    pub cause: Vec<String>,
    /// Empty: the draft keeps its own.
    pub desc: String,
    /// The type it gets; a plain task: the draft keeps its own.
    pub kind: Kind,
}

/// An answer a question offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub label: String,
    pub desc: String,
}

/// A question the agent asks the owner with the model's own tool (`AskUserQuestion`), which `tf
/// hook` or `tf host` brought.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Question {
    pub key: String,
    pub text: String,
    pub answer: Option<String>,
    pub header: String,
    pub options: Vec<Choice>,
    /// Several of the options may be chosen.
    pub multi: bool,
    /// Asked in plan mode: it is about the work, and its answer is written with the plan. Any other
    /// question is about the session.
    pub planned: bool,
}

/// The header of the question that asks how a session ends (`skill/tf-followup`). In plan mode it is a
/// question of the plan, as any other, but its answer is in the text of the plan and is no task. After
/// it, when the chosen end does not fit, it belongs to the session, and the page shows it on its card.
pub const END_HEADER: &str = "End session";

impl Question {
    /// Whether its answer may be changed as long as the plan is made: it is answered and part of the plan.
    pub fn may_change(&self) -> bool {
        self.answer.is_some() && self.planned
    }

    /// Whether it asks how the session ends, in the planning or after the work.
    pub fn asks_end(&self) -> bool {
        self.header.trim().eq_ignore_ascii_case(END_HEADER)
    }

    /// Whether the session waits with its end for the answer: the work is over.
    pub fn ends(&self) -> bool {
        self.asks_end() && !self.planned
    }

    /// The title of its task: the sentence that asks, without the task it names in front
    /// (`Task 12:`, `p1:`), with a lowercase start, cut to the length of a title: its description has all of it.
    fn title(&self) -> String {
        let text = without_causes(&self.text);
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let names = |s: &str| {
            let word = s.split_whitespace().last().unwrap_or("");
            let key = word.strip_prefix('p').unwrap_or(word);
            let task = s.len() == word.len() || s.eq_ignore_ascii_case(&format!("task {word}"));
            task && !key.is_empty() && key.bytes().all(|b| b.is_ascii_digit())
        };
        let text = match text.split_once(": ") {
            Some((name, rest)) if names(name) => rest,
            _ => &text,
        };
        let mut sentences = vec![];
        let mut rest = text;
        while let Some(at) = [". ", "? ", "! "].iter().filter_map(|e| rest.find(e)).min() {
            sentences.push(&rest[..at + 1]);
            rest = &rest[at + 2..];
        }
        sentences.push(rest);
        let asks = sentences.iter().find(|s| s.ends_with('?'));
        let title = asks.or(sentences.first()).copied().unwrap_or(text);
        // a word in capitals keeps them (`API`)
        let mut chars = title.chars();
        let title = match (chars.next(), chars.next()) {
            (Some(a), Some(b)) if a.is_uppercase() && !b.is_uppercase() => {
                a.to_lowercase().collect::<String>() + &title[a.len_utf8()..]
            }
            _ => title.to_string(),
        };
        task::fit_title(&title, "…")
    }

    /// The description of its task: the question as it was asked, and its options.
    fn desc(&self) -> String {
        let mut out = self.text.trim().to_string();
        for (i, o) in self.options.iter().enumerate() {
            out.push_str(if i == 0 { "\n\n" } else { "\n" });
            out.push_str(&format!("* {}", o.label.trim()));
            if !o.desc.trim().is_empty() {
                let desc = o.desc.split_whitespace().collect::<Vec<_>>().join(" ");
                out.push_str(&format!(": {desc}"));
            }
        }
        out
    }
}

/// What can happen to a plan: the only ways to change it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Add {
        title: String,
        tags: Vec<String>,
        after: Vec<String>,
        desc: String,
    },
    /// It replaces the earlier rework of the same draft.
    Prepare(Rework),
    /// A question of the model's own tool; its key and its answer are not read.
    Ask(Question),
    Answer(String, String),
    Decline(String),
    Restore(String),
    Edit(String, String),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Plan {
    pub proposals: Vec<Proposal>,
    pub questions: Vec<Question>,
    /// The drafts the agent reworks, one entry a draft.
    pub drafts: Vec<Rework>,
    last: (usize, usize),
    /// The number of the plan among the ones of the server: it makes the ids of its cards.
    n: u64,
}

impl Plan {
    pub fn new(n: u64) -> Plan {
        Plan {
            n,
            ..Plan::default()
        }
    }

    pub fn is_empty(&self) -> bool {
        self.proposals.is_empty() && self.questions.is_empty() && self.drafts.is_empty()
    }

    /// The id of the card of the proposal or the question `key` (`p1`, `q1`): the same as long as
    /// the plan lives, and never the id of a task.
    pub fn card(&self, key: &str) -> u64 {
        let of = u64::from(key.starts_with('q'));
        let i = key[1..].parse::<u64>().unwrap_or(0);
        first_card(self.n) + (2 * i + of) % SPAN
    }

    /// Forgets the questions of the model's own tool among `keys` that have no answer: the tool
    /// call that asked them is over.
    pub fn withdraw(&mut self, keys: Option<&[String]>) {
        self.questions
            .retain(|q| q.answer.is_some() || keys.is_some_and(|k| !k.contains(&q.key)));
    }

    /// Applies one event; returns the key it made, or empty. The plan changes here and nowhere else.
    pub fn step(&mut self, e: Event) -> Result<String, &'static str> {
        match e {
            Event::Add {
                title,
                tags,
                after,
                desc,
            } => {
                let title = title.trim().to_string();
                if title.is_empty() || title.contains('\n') {
                    return Err("the title is one non-empty line");
                }
                good_tags(&tags)?;
                if !after.iter().all(|a| self.links_to(a)) {
                    return Err("--after is a task id or the key of an earlier proposal");
                }
                self.last.0 += 1;
                let key = format!("p{}", self.last.0);
                self.proposals.push(Proposal {
                    key: key.clone(),
                    title,
                    tags,
                    after,
                    desc,
                    declined: false,
                });
                Ok(key)
            }
            Event::Prepare(d) => {
                let title = d.title.trim().to_string();
                if title.is_empty() || title.contains('\n') {
                    return Err("the title is one non-empty line");
                }
                good_tags(&d.tags)?;
                let mut links = d.after.iter().chain(&d.before).chain(&d.cause);
                if !links.all(|a| self.links_to(a)) {
                    return Err("a link is a task id or the key of an earlier proposal");
                }
                let id = d.id;
                let d = Rework { title, ..d };
                match self.drafts.iter_mut().find(|x| x.id == id) {
                    Some(x) => *x = d,
                    None => self.drafts.push(d),
                }
                Ok(id.to_string())
            }
            Event::Ask(q) => {
                if q.text.trim().is_empty() {
                    return Err("the question is not empty");
                }
                // the same question asked again is the same card
                let again = |x: &&Question| x.text == q.text && x.answer.is_none();
                if let Some(x) = self.questions.iter().find(again) {
                    return Ok(x.key.clone());
                }
                self.last.1 += 1;
                let key = format!("q{}", self.last.1);
                self.questions.push(Question {
                    key: key.clone(),
                    answer: None,
                    ..q
                });
                Ok(key)
            }
            Event::Answer(key, text) => {
                let q = self
                    .questions
                    .iter_mut()
                    .find(|q| q.key == key)
                    .ok_or("no such question")?;
                q.answer = Some(text.trim().to_string()).filter(|a| !a.is_empty());
                Ok(String::new())
            }
            Event::Decline(key) | Event::Restore(key) | Event::Edit(key, _)
                if !self.proposals.iter().any(|p| p.key == key) =>
            {
                Err("no such proposal")
            }
            Event::Decline(key) => {
                self.proposal(&key).declined = true;
                Ok(String::new())
            }
            Event::Restore(key) => {
                self.proposal(&key).declined = false;
                Ok(String::new())
            }
            Event::Edit(key, title) => {
                let title = title.trim();
                if title.is_empty() || title.contains('\n') {
                    return Err("the title is one non-empty line");
                }
                self.proposal(&key).title = title.to_string();
                Ok(String::new())
            }
        }
    }

    /// Whether `a` can be the end of a link: a task id, or the key of a proposal that stands.
    pub fn links_to(&self, a: &str) -> bool {
        a.parse::<u64>().is_ok() || self.proposals.iter().any(|p| p.key == a && !p.declined)
    }

    fn proposal(&mut self, key: &str) -> &mut Proposal {
        self.proposals.iter_mut().find(|p| p.key == key).unwrap()
    }

    /// The proposals that stand: not declined, and whose `after` keys stand too, in order.
    pub fn standing(&self) -> Vec<&Proposal> {
        let mut out: Vec<&Proposal> = vec![];
        for p in self.proposals.iter().filter(|p| !p.declined) {
            let ok = p
                .after
                .iter()
                .all(|a| a.parse::<u64>().is_ok() || out.iter().any(|o| &o.key == a));
            if ok {
                out.push(p);
            }
        }
        out
    }

    /// The text the server sends and the cli reads: a line a record, the fields split by tabs, with
    /// `\\`, tab and newline escaped.
    pub fn encode(&self) -> String {
        let mut out = String::new();
        for p in &self.proposals {
            out.push_str(&format!(
                "p\t{}\t{}\t{}\t{}\t{}\t{}\n",
                p.key,
                if p.declined { "declined" } else { "open" },
                esc(&p.title),
                p.tags.join(","),
                p.after.join(","),
                esc(&p.desc)
            ));
        }
        for d in &self.drafts {
            out.push_str(&format!(
                "d\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                d.id,
                d.kind.name(),
                esc(&d.title),
                d.tags.join(","),
                d.after.join(","),
                d.before.join(","),
                d.cause.join(","),
                esc(&d.desc)
            ));
        }
        for q in &self.questions {
            out.push_str(&format!(
                "q\t{}\t{}\t{}\t{}",
                q.key,
                esc(&q.text),
                esc(q.answer.as_deref().unwrap_or("")),
                match q.planned {
                    true if q.asks_end() => "end",
                    true => "plan",
                    false => "session",
                }
            ));
            for o in &q.options {
                out.push_str(&format!("\t{}\t{}", esc(&o.label), esc(&o.desc)));
            }
            out.push('\n');
        }
        out
    }

    pub fn decode(text: &str) -> Plan {
        let mut plan = Plan::default();
        for line in text.lines() {
            let f: Vec<&str> = line.split('\t').collect();
            let list = |s: &str| -> Vec<String> {
                s.split(',')
                    .filter(|x| !x.is_empty())
                    .map(str::to_string)
                    .collect()
            };
            match f.as_slice() {
                ["p", key, state, title, tags, after, desc] => plan.proposals.push(Proposal {
                    key: key.to_string(),
                    title: unesc(title),
                    tags: list(tags),
                    after: list(after),
                    desc: unesc(desc),
                    declined: *state == "declined",
                }),
                ["d", id, kind, title, tags, after, before, cause, desc] => {
                    if let (Ok(id), Some(kind)) = (id.parse(), kind_of(kind)) {
                        plan.drafts.push(Rework {
                            id,
                            title: unesc(title),
                            tags: list(tags),
                            after: list(after),
                            before: list(before),
                            cause: list(cause),
                            desc: unesc(desc),
                            kind,
                        });
                    }
                }
                ["q", key, text, answer, when, options @ ..] => plan.questions.push(Question {
                    key: key.to_string(),
                    text: unesc(text),
                    answer: Some(unesc(answer)).filter(|a| !a.is_empty()),
                    planned: ["plan", "end"].contains(when),
                    header: match *when {
                        "end" => END_HEADER.into(),
                        _ => String::new(),
                    },
                    options: options
                        .chunks_exact(2)
                        .map(|o| Choice {
                            label: unesc(o[0]),
                            desc: unesc(o[1]),
                        })
                        .collect(),
                    ..Question::default()
                }),
                _ => {}
            }
        }
        plan
    }
}

fn good_tags(tags: &[String]) -> Result<(), &'static str> {
    let bad = |t: &String| {
        t.is_empty() || t.chars().any(char::is_whitespace) || t.chars().all(|c| c.is_ascii_digit())
    };
    if tags.iter().any(bad) {
        return Err("a tag has no spaces and is not all digits");
    }
    Ok(())
}

/// The type a prepared draft can get, by its name.
fn kind_of(name: &str) -> Option<Kind> {
    Kind::named(name).filter(|k| *k != Kind::Job)
}

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('\t', "\\t")
        .replace('\n', "\\n")
        .replace('\r', "")
}

fn unesc(s: &str) -> String {
    let mut out = String::new();
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match it.next() {
            Some('t') => out.push('\t'),
            Some('n') => out.push('\n'),
            Some(o) => out.push(o),
            None => {}
        }
    }
    out
}

/// The tasks of the session a plan is of, from the text the server sends.
fn tasks_of(text: &str) -> Vec<u64> {
    let line = text.lines().find_map(|l| l.strip_prefix("s\t"));
    let ids = line.unwrap_or("").split(' ');
    ids.filter_map(|t| t.parse().ok()).collect()
}

/// A request body of `add`: header lines `title:`, `tag:`, `after:`, a blank line, the description.
pub fn add_body(title: &str, tags: &[String], after: &[String], desc: &str) -> String {
    let mut out = format!("title: {title}\n");
    for t in tags {
        out.push_str(&format!("tag: {t}\n"));
    }
    for a in after {
        out.push_str(&format!("after: {a}\n"));
    }
    out.push('\n');
    out.push_str(desc);
    out
}

pub fn parse_add(body: &str) -> Result<Event, &'static str> {
    let (head, desc) = body.split_once("\n\n").unwrap_or((body, ""));
    let (mut title, mut tags, mut after) = (None, vec![], vec![]);
    for l in head.lines() {
        match l.split_once(": ") {
            Some(("title", v)) => title = Some(v.to_string()),
            Some(("tag", v)) => tags.push(v.to_string()),
            Some(("after", v)) => after.push(v.to_string()),
            _ => {
                return Err(
                    "body is `title:`, `tag:`, `after:` lines, a blank line, the description",
                )
            }
        }
    }
    Ok(Event::Add {
        title: title.ok_or("no title")?,
        tags,
        after,
        desc: desc.to_string(),
    })
}

/// A request body of `prepare`: header lines `task:`, `type:`, `title:`, `tag:`, `after:`,
/// `before:`, a blank line, the description.
pub fn prepare_body(d: &Rework) -> String {
    let mut out = format!(
        "task: {}\ntype: {}\ntitle: {}\n",
        d.id,
        d.kind.name(),
        d.title
    );
    for (name, values) in [
        ("tag", &d.tags),
        ("after", &d.after),
        ("before", &d.before),
        ("cause", &d.cause),
    ] {
        for v in values {
            out.push_str(&format!("{name}: {v}\n"));
        }
    }
    out.push('\n');
    out.push_str(&d.desc);
    out
}

pub fn parse_prepare(body: &str) -> Result<Rework, &'static str> {
    let (head, desc) = body.split_once("\n\n").unwrap_or((body, ""));
    let (mut id, mut title) = (None, None);
    let mut d = Rework {
        id: 0,
        title: String::new(),
        tags: vec![],
        after: vec![],
        before: vec![],
        cause: vec![],
        desc: desc.to_string(),
        kind: Kind::Task,
    };
    for l in head.lines() {
        match l.split_once(": ") {
            Some(("task", v)) => id = v.parse().ok(),
            Some(("type", v)) => {
                d.kind = kind_of(v).ok_or("a draft becomes a task, a bug or a question")?
            }
            Some(("title", v)) => title = Some(v.to_string()),
            Some(("tag", v)) => d.tags.push(v.to_string()),
            Some(("after", v)) => d.after.push(v.to_string()),
            Some(("before", v)) => d.before.push(v.to_string()),
            Some(("cause", v)) => d.cause.push(v.to_string()),
            _ => return Err("body is header lines, a blank line, the description"),
        }
    }
    d.id = id.ok_or("no task id")?;
    d.title = title.ok_or("no title")?;
    Ok(d)
}

/// What the cli asks the ui to do.
#[derive(Debug, PartialEq)]
enum Cmd {
    /// A request to the server: method, path, body, and the tags it gives to a task.
    Send(&'static str, String, String, Vec<String>),
    Commit(String),
    Guess(String),
    Groomed(String),
    Changes(u64),
    Show(u64),
    /// The text of a plan.
    Check(String),
}

fn parse(args: &[String], stdin: impl Fn() -> Result<String, String>) -> Result<Cmd, String> {
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    match a.as_slice() {
        ["add", g, rest @ ..] if !rest.is_empty() => {
            let g = session::named(g)?;
            let (mut title, mut tags, mut after, mut desc) = (None, vec![], vec![], String::new());
            let mut it = rest.iter();
            while let Some(w) = it.next() {
                match *w {
                    "-t" => tags.push(it.next().ok_or("-t needs a tag")?.to_string()),
                    "--after" => after.push(it.next().ok_or("--after needs an id")?.to_string()),
                    "-d" => {
                        let d = it.next().ok_or("-d needs a text or -")?;
                        desc = if *d == "-" { stdin()? } else { d.to_string() };
                    }
                    w if w.starts_with('-') && w.len() > 1 => {
                        return Err(format!("unknown option `{w}`"))
                    }
                    w if title.is_none() => title = Some(w.to_string()),
                    _ => return Err("one title: quote it".into()),
                }
            }
            let title = title.ok_or("no title")?;
            task::check_title(&title)?;
            Ok(Cmd::Send(
                "POST",
                format!("/plan/{g}/add"),
                add_body(&title, &tags, &after, &desc),
                tags,
            ))
        }
        ["prepare", g, id, rest @ ..] => {
            let g = session::named(g)?;
            let mut d = Rework {
                id: id.parse().map_err(|_| format!("`{id}` is not a task id"))?,
                title: String::new(),
                tags: vec![],
                after: vec![],
                before: vec![],
                cause: vec![],
                desc: String::new(),
                kind: Kind::Task,
            };
            // a list takes every word up to the next option, as in `tf prepare`
            let (mut opt, mut words): (&str, Vec<&str>) = ("", vec![]);
            for w in rest {
                match *w {
                    "--bug" | "-q" if d.kind != Kind::Task => {
                        return Err("--bug and -q do not combine".into())
                    }
                    "--bug" => (d.kind, opt) = (Kind::Bug, ""),
                    "-q" => (d.kind, opt) = (Kind::Question, ""),
                    "--title" | "-d" | "-t" | "--after" | "--before" | "--cause" => opt = w,
                    w if task::is_flag(w) => return Err(format!("unknown option `{w}`")),
                    w => match opt {
                        "--title" => words.push(w),
                        "-d" if w == "-" => d.desc = stdin()?,
                        "-d" => d.desc = [d.desc.as_str(), w].join(" ").trim().to_string(),
                        "-t" => d.tags.push(w.to_string()),
                        "--after" => d.after.push(w.to_string()),
                        "--before" => d.before.push(w.to_string()),
                        "--cause" => d.cause.push(w.to_string()),
                        _ => return Err(format!("unexpected `{w}`")),
                    },
                }
            }
            d.title = words.join(" ");
            if d.title.is_empty() {
                return Err("--title is missing".into());
            }
            task::check_title(&d.title)?;
            Ok(Cmd::Send(
                "POST",
                format!("/plan/{g}/prepare"),
                prepare_body(&d),
                d.tags,
            ))
        }
        ["list", g] | ["answers", g] => Ok(Cmd::Send(
            "GET",
            format!("/plan/{}", session::named(g)?),
            a[0].to_string(),
            vec![],
        )),
        ["guess", g] => Ok(Cmd::Guess(session::named(g)?)),
        ["groomed", g] => Ok(Cmd::Groomed(session::named(g)?)),
        ["changes", since] => Ok(Cmd::Changes(
            since.parse().map_err(|_| "`since` is a number")?,
        )),
        ["commit", g] => Ok(Cmd::Commit(session::named(g)?)),
        ["show", g] => Ok(Cmd::Show(
            g.parse()
                .map_err(|_| "`session` is the number of a session")?,
        )),
        ["check", "-"] => Ok(Cmd::Check(stdin()?)),
        ["check", file] => std::fs::read_to_string(file)
            .map(Cmd::Check)
            .map_err(|e| format!("{file}: {e}")),
        ["discard", g] => Ok(Cmd::Send(
            "DELETE",
            format!("/plan/{}", session::named(g)?),
            String::new(),
            vec![],
        )),
        _ => Err("bad arguments".into()),
    }
}

/// Resolves the `after` of a proposal: an id, or the id of the task the key made.
fn resolve(after: &[String], made: &[(String, u64)]) -> Result<Vec<u64>, String> {
    after
        .iter()
        .map(|a| match a.parse::<u64>() {
            Ok(id) => Ok(id),
            Err(_) => made
                .iter()
                .find(|(k, _)| k == a)
                .map(|(_, id)| *id)
                .ok_or(format!(
                    "{a} is not written before the task that waits for it"
                )),
        })
        .collect()
}

/// The tasks a text names as a cause: the id or the key after each `^` (`(from ^123)`), in order.
pub fn causes(text: &str) -> Vec<String> {
    cause_marks()
        .captures_iter(text)
        .map(|c| c[1].to_string())
        .collect()
}

fn cause_marks() -> regex::Regex {
    regex::Regex::new(r"\^(p?\d+)\b").unwrap()
}

/// The text without the causes it names, each with the brackets around it.
pub fn without_causes(text: &str) -> String {
    let brackets = regex::Regex::new(r"\s*\([^()]*\^p?\d+\b[^()]*\)").unwrap();
    let text = brackets.replace_all(text, "");
    cause_marks().replace_all(&text, "").trim_end().to_string()
}

/// The tasks a question is about, as the page draws it (`model::asked_of`): the first proposal (by its
/// key) or task (by its id) its text names, else every open task of the session (`own`), else the first new
/// task. A cause (`^`) is not what it is about.
fn asked_of(
    text: &str,
    own: &[u64],
    made: &[(String, u64)],
    doc: &crate::tfmd::parser::Document,
) -> Vec<u64> {
    let known = |id: &u64| doc.find(*id).is_some();
    let named = |word: &str| {
        let key = made.iter().find(|(k, _)| k == word).map(|(_, id)| *id);
        key.or_else(|| word.parse().ok().filter(known))
    };
    let text = without_causes(text);
    let named = text.split(|c: char| !c.is_alphanumeric()).find_map(named);
    match named {
        Some(id) => vec![id],
        None if !own.is_empty() => own.to_vec(),
        None => made.first().map(|(_, id)| *id).into_iter().collect(),
    }
}

/// The batch of `commit`: the standing proposals become tasks (`[todo]`), every question
/// answered in plan mode a closed question task (`task::new_answered`), and the reworked drafts are prepared (`task::prepare`). A draft that is
/// none any more (the owner opened, closed or removed it meanwhile) is left as it is, and the message
/// says so. Returns the message and the ids written.
pub fn write(
    doc: &mut crate::tfmd::parser::Document,
    others: &crate::tfmd::Others,
    plan: &Plan,
    session: &[u64],
    now: u64,
) -> Result<(String, Vec<u64>), String> {
    let mut made: Vec<(String, u64)> = vec![];
    let mut ids = vec![];
    for p in plan.standing() {
        let n = NewTask {
            tags: p.tags.clone(),
            desc: p.desc.clone(),
            after: resolve(&p.after, &made)?,
            before: vec![],
            cause: vec![],
            pic: Pic::Todo,
            kind: None,
            priority: None,
            first: false,
        };
        let id = task::new_task(doc, &p.title, &n, now, others)?;
        made.push((p.key.clone(), id));
        ids.push(id);
    }
    let mut msg = format!("created {}", ids.len());
    if !ids.is_empty() {
        let list: Vec<String> = ids.iter().map(u64::to_string).collect();
        msg.push_str(&format!(": {}", list.join(" ")));
    }
    let mut prepared = vec![];
    for d in &plan.drafts {
        let at = doc.find(d.id);
        if !at.is_some_and(|i| doc.tasks[i].pic == Some(Pic::Draft)) {
            msg.push_str(&format!(
                ", {} is no draft of this file: left as it is",
                d.id
            ));
            continue;
        }
        // a link to a proposal that was declined goes with it
        let links = |of: &[String]| {
            let stands =
                |a: &&String| a.parse::<u64>().is_ok() || made.iter().any(|(k, _)| k == *a);
            resolve(
                &of.iter().filter(stands).cloned().collect::<Vec<_>>(),
                &made,
            )
        };
        let n = NewTask {
            tags: d.tags.clone(),
            desc: d.desc.clone(),
            after: links(&d.after)?,
            before: links(&d.before)?,
            cause: links(&d.cause)?,
            pic: Pic::Todo,
            kind: Some(d.kind).filter(|k| *k != Kind::Task),
            priority: None,
            first: false,
        };
        task::prepare(doc, d.id, &d.title, &n, others)?;
        prepared.push(d.id);
        msg.push_str(&format!(", prepared {}", d.id));
    }
    let open = |id: &&u64| doc.find(**id).is_some_and(|i| doc.tasks[i].is_open());
    let own: Vec<u64> = session.iter().filter(open).copied().collect();
    let mut asked = vec![];
    // the last one first: each goes to the top of the closed tasks, and the first ends up there
    // how the session ends is in the text of the plan, and no decision about a task
    let decides = |q: &&Question| q.planned && !q.asks_end();
    for q in plan.questions.iter().rev().filter(decides) {
        let Some(answer) = &q.answer else { continue };
        let of = asked_of(&q.text, &own, &made, doc);
        let is_new = |id: &u64| made.iter().any(|(_, m)| m == id);
        let known = |id: &u64| doc.find(*id).is_some() || others.file.contains_key(id);
        let mut from = vec![];
        for name in causes(&q.text) {
            let key = made.iter().find(|(k, _)| *k == name).map(|(_, id)| *id);
            match key.or_else(|| name.parse().ok().filter(known)) {
                Some(id) if !from.contains(&id) => from.push(id),
                Some(_) => {}
                None => msg.push_str(&format!(", no task {name} to name as a cause")),
            }
        }
        // no earlier task left the case open: it came from the planning of this one
        if from.is_empty() {
            let planned = of.iter().copied().filter(|id| !is_new(id));
            from = planned.collect();
            if from.is_empty() {
                from = if own.is_empty() {
                    of.clone()
                } else {
                    own.clone()
                };
            }
        }
        let (title, desc) = (q.title(), q.desc());
        let id = task::new_answered(doc, &title, &desc, answer, &of, from, now, others)?;
        asked.insert(0, id);
    }
    if !asked.is_empty() {
        let list: Vec<String> = asked.iter().map(u64::to_string).collect();
        msg.push_str(&format!(", questions {}", list.join(" ")));
    }
    ids.extend(prepared);
    ids.extend(asked);
    Ok((msg, ids))
}

/// What stands before the reason why a plan may not be queued (`progress::queueable`).
pub const ONLY_MERGED: &str = "only a plan whose end merges may be queued";

/// The one thing to say with no ui: the agent has to write the tasks itself.
const NO_UI: &str = "no ui is running: nothing to commit, write the tasks with `tf new` and the drafts with `tf prepare`";

pub fn run(args: &[String]) -> ExitCode {
    let stdin = || {
        let mut s = String::new();
        std::io::Read::read_to_string(&mut std::io::stdin(), &mut s)
            .map_err(|e| format!("stdin: {e}"))?;
        Ok(s)
    };
    let cmd = match parse(args, stdin) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("tf plan: {e}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    if let Cmd::Check(text) = &cmd {
        return match crate::progress::queueable(text) {
            Ok(()) => {
                println!("may be queued");
                ExitCode::SUCCESS
            }
            Err(why) => {
                eprintln!("tf plan: {ONLY_MERGED}: {why}");
                ExitCode::FAILURE
            }
        };
    }
    let root = match session::root() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let Some(port) = session::port() else {
        return match cmd {
            Cmd::Commit(_) => {
                eprintln!("tf plan: {NO_UI}");
                ExitCode::FAILURE
            }
            Cmd::Show(_) => {
                eprintln!("tf plan: no ui is running, and the saved plans are there: `tf ui`");
                ExitCode::FAILURE
            }
            _ => ExitCode::SUCCESS,
        };
    };
    let ask = |method: &'static str, path: String, body: String| {
        session::send(
            port,
            &session::Request {
                method,
                path,
                body,
                wait: 0,
            },
            &root,
        )
    };
    let fail = |e: String| {
        eprintln!("tf plan: {e}");
        ExitCode::FAILURE
    };
    match cmd {
        Cmd::Send(method, path, body, tags) => {
            let view = (method == "GET").then(|| body.clone());
            let body = if view.is_some() { String::new() } else { body };
            match ask(method, path, body) {
                // to forget a plan that is not there is no failure
                Ok(Some((404, _))) if method == "DELETE" => {
                    println!("no plan to forget");
                    ExitCode::SUCCESS
                }
                Ok(None) => ExitCode::SUCCESS,
                Ok(Some((200, text))) => {
                    match view.as_deref() {
                        Some("answers") => {
                            for q in Plan::decode(&text).questions {
                                println!("{}\t{}\t{}", q.key, q.text, q.answer.unwrap_or_default());
                            }
                        }
                        Some(_) => {
                            let plan = Plan::decode(&text);
                            for p in &plan.proposals {
                                let mark = if p.declined { " (declined)" } else { "" };
                                println!("{} {}{mark}", p.key, p.title);
                            }
                            for d in &plan.drafts {
                                println!("{} {} (reworked draft)", d.id, d.title);
                            }
                            for q in &plan.questions {
                                println!(
                                    "{} {} -> {}",
                                    q.key,
                                    q.text,
                                    q.answer.as_deref().unwrap_or("(no answer yet)")
                                );
                            }
                        }
                        None => {
                            println!("{}", text.trim());
                            crate::tags::remind(&tags);
                        }
                    }
                    ExitCode::SUCCESS
                }
                Ok(Some((code, text))) => fail(format!("the ui answered {code}: {text}")),
                Err(e) => fail(e),
            }
        }
        // with nothing to say it is no failure: the agent maps and reworks the task by itself
        Cmd::Guess(ref g) | Cmd::Groomed(ref g) => {
            let (what, wait) = match cmd {
                Cmd::Groomed(_) => ("groomed", crate::ui::GROOMED_WAIT),
                _ => ("guess", crate::ui::GUESS_WAIT),
            };
            let r = session::Request {
                method: "GET",
                path: format!("/plan/{g}/{what}"),
                body: String::new(),
                wait: wait.as_secs(),
            };
            match session::send(port, &r, &root) {
                Ok(Some((200, text))) => print!("{text}"),
                Ok(_) => {}
                Err(e) => return fail(e),
            }
            ExitCode::SUCCESS
        }
        Cmd::Check(_) => unreachable!("it needs no ui: answered above"),
        Cmd::Changes(since) => match ask("GET", format!("/changes?since={since}"), String::new()) {
            Ok(Some((200, text))) => {
                print!("{text}");
                ExitCode::SUCCESS
            }
            Ok(None) => ExitCode::SUCCESS,
            Ok(Some((code, text))) => fail(format!("the ui answered {code}: {text}")),
            Err(e) => fail(e),
        },
        Cmd::Show(g) => match ask("GET", format!("/plan/{g}/saved"), String::new()) {
            Ok(Some((200, text))) => {
                let (tasks, changed, plan) = shown(&text, &crate::tfmd::World::load("plan"));
                println!("tasks: {}\n\n{plan}", tasks.join(" "));
                if changed.is_empty() {
                    return ExitCode::SUCCESS;
                }
                fail(format!(
                    "the plan is outdated: changed since it was saved: {}",
                    changed.join(" ")
                ))
            }
            Ok(Some((404, _))) => fail(format!("no saved plan of the session {g}")),
            Ok(Some((code, text))) => fail(format!("the ui answered {code}: {text}")),
            Ok(None) => fail("the ui does not answer".into()),
            Err(e) => fail(e),
        },
        Cmd::Commit(g) => {
            let cwd = std::env::current_dir().map_err(|e| e.to_string());
            let path = cwd.and_then(|d| crate::tfmd::find_tf_md(&d));
            let written = path.and_then(|path| {
                let w = commit(&path, &g, "plan commit", &ask)?;
                println!("{}\nupdated {}", w.msg, path.display());
                Ok(w.body())
            });
            let body = match written {
                Ok(body) => body,
                Err(e) => return fail(e),
            };
            match ask("POST", format!("/plan/{g}/committed"), body) {
                Ok(Some((200, _)) | None) => ExitCode::SUCCESS,
                Ok(Some((code, text))) => fail(format!(
                    "written, but the ui was not told: it answered {code}: {text}"
                )),
                Err(e) => fail(format!("written, but the ui was not told: {e}")),
            }
        }
    }
}

/// A saved plan as the ui gives it (`<task> <mark>` lines, an empty line, the text): its tasks,
/// the ones that are not as they were or are gone, and the text.
fn shown<'a>(text: &'a str, world: &crate::tfmd::World) -> (Vec<&'a str>, Vec<&'a str>, &'a str) {
    let (marks, plan) = text.split_once("\n\n").unwrap_or((text, ""));
    let marks = marks.lines().filter_map(|l| l.split_once(' '));
    let same = |id: &str, mark: &str| {
        let id = id.parse().ok();
        let mut docs = world.files.iter().map(|(_, d)| d);
        let task = id.and_then(|id| docs.find_map(|d| d.find(id).map(|i| &d.tasks[i])));
        task.is_some_and(|t| t.mark() == mark)
    };
    let (mut tasks, mut changed) = (vec![], vec![]);
    for (id, mark) in marks {
        tasks.push(id);
        if !same(id, mark) {
            changed.push(id);
        }
    }
    (tasks, changed, plan)
}

/// What the commit of a plan wrote: the message, the ids, and the id of each proposal by its key.
#[derive(Default)]
struct Written {
    msg: String,
    ids: Vec<u64>,
    keys: Vec<(String, u64)>,
}

impl Written {
    /// What the ui is told: the ids on the first line, then a line `<key> <id>` for each proposal.
    fn body(&self) -> String {
        let keys = self.keys.iter().map(|(k, id)| format!("{k} {id}\n"));
        let ids: Vec<String> = self.ids.iter().map(u64::to_string).collect();
        format!("{}\n{}", ids.join(" "), keys.collect::<String>())
    }
}

/// One request to the ui: the method, the path and the body; None when no ui runs.
type Ask<'a> = dyn Fn(&'static str, String, String) -> Result<Option<(u16, String)>, String> + 'a;

/// Writes the plan of the session `g` to the `tf.md` at `path`. The lock is held from the read of
/// the file to its save, and the plan is read inside it, so what the owner answered until then is
/// in the batch.
fn commit(path: &std::path::Path, g: &str, cmd: &str, ask: &Ask) -> Result<Written, String> {
    let mut out = Written::default();
    let msg = task::edit_path(cmd, path, |doc, others| {
        let (tasks, plan) = match ask("GET", format!("/plan/{g}"), String::new())? {
            Some((200, text)) => (tasks_of(&text), Plan::decode(&text)),
            Some((code, text)) => return Err(format!("the ui answered {code}: {text}")),
            None => return Err(NO_UI.into()),
        };
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let (msg, ids) = write(doc, others, &plan, &tasks, now)?;
        // the proposals that stand are written first, in their order
        let keys = plan.standing().into_iter().map(|p| p.key.clone());
        out.keys = keys.zip(ids.iter().copied()).collect();
        out.ids = ids;
        Ok(msg)
    })?;
    out.msg = msg;
    Ok(out)
}

/// `save as plan`, which the owner chose on the page: the plan of the Claude Code session `claude`
/// is written to the `tf.md` at `path` as `tf plan commit` does, and the ui keeps its text. The
/// process that holds the plan runs it (`tf hook`, `tf host`): the server writes no `tf.md`, and
/// the model has no part in it.
pub fn save(port: u16, path: &std::path::Path, claude: &str) -> Result<(), String> {
    let root = path.parent().and_then(std::path::Path::parent);
    let root = root.ok_or("no project")?;
    let ask = |method: &'static str, path: String, body: String| {
        let wait = 0;
        let r = session::Request {
            method,
            path,
            body,
            wait,
        };
        session::send_as(port, &r, root, Some(claude))
    };
    let w = commit(path, "-", "plan save", &ask)?;
    match ask("POST", "/plan/-/saved".into(), w.body())? {
        Some((200, _)) => Ok(()),
        Some((code, text)) => Err(format!(
            "the tasks are written, but the ui did not keep the plan: {code}: {text}"
        )),
        None => Err("the tasks are written, but the ui is gone: the plan is not kept".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tfmd::{parser::Document, Others};

    fn add(plan: &mut Plan, title: &str, after: &[&str]) -> String {
        plan.step(Event::Add {
            title: title.into(),
            tags: vec!["ui".into()],
            after: after.iter().map(|s| s.to_string()).collect(),
            desc: "line one\nline two".into(),
        })
        .unwrap()
    }

    /// The model asks `text`.
    fn asked(text: &str) -> Event {
        Event::Ask(Question {
            text: text.into(),
            planned: true,
            ..Question::default()
        })
    }

    #[test]
    fn a_proposal_is_declined_edited_and_restored_in_place() {
        let mut p = Plan::default();
        assert_eq!(add(&mut p, "first", &[]), "p1");
        assert_eq!(add(&mut p, "second", &["p1"]), "p2");
        assert_eq!(p.step(asked("which?")), Ok("q1".into()));
        p.step(Event::Edit("p2".into(), "second, edited".into()))
            .unwrap();
        p.step(Event::Decline("p1".into())).unwrap();
        // the second waits for a declined one: it does not stand either
        assert!(p.standing().is_empty());
        p.step(Event::Restore("p1".into())).unwrap();
        let t: Vec<_> = p.standing().iter().map(|x| x.title.clone()).collect();
        assert_eq!(t, ["first", "second, edited"]);
        assert_eq!(p.step(Event::Decline("p9".into())), Err("no such proposal"));
        assert_eq!(
            p.step(Event::Answer("q9".into(), "x".into())),
            Err("no such question")
        );
        // a task cannot wait for a key that was never proposed
        let bad = p.step(Event::Add {
            title: "x".into(),
            tags: vec![],
            after: vec!["p7".into()],
            desc: String::new(),
        });
        assert!(bad.is_err());
        assert!(p
            .step(Event::Add {
                title: "1234".into(),
                tags: vec!["12".into()],
                after: vec![],
                desc: String::new()
            })
            .is_err());
    }

    #[test]
    fn a_card_of_a_plan_has_an_id_of_its_own_that_is_no_task() {
        let (a, b) = (Plan::new(1), Plan::new(2));
        let mut ids: Vec<u64> = [&a, &b]
            .iter()
            .flat_map(|p| ["p1", "p2", "q1", "q2"].map(|k| p.card(k)))
            .chain([first_card(1), first_card(2)])
            .collect();
        assert!(ids.iter().all(|i| *i >= TRANSIENT && *i < 1 << 53));
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), 10);
        // a unix time stays far below, for longer than anyone needs
        assert!(99_999_999_999 < TRANSIENT);
    }

    #[test]
    fn a_question_of_the_model_is_asked_once_and_withdrawn_unanswered() {
        let mut p = Plan::new(1);
        let q = |t: &str| {
            Event::Ask(Question {
                text: t.into(),
                options: vec![Choice {
                    label: "a".into(),
                    desc: String::new(),
                }],
                ..Question::default()
            })
        };
        assert_eq!(p.step(q("one?")), Ok("q1".into()));
        assert_eq!(p.step(q("one?")), Ok("q1".into()));
        assert_eq!(p.step(q("two?")), Ok("q2".into()));
        p.step(Event::Answer("q1".into(), "a".into())).unwrap();
        // the answered one stays
        p.withdraw(None);
        let keys: Vec<&str> = p.questions.iter().map(|q| q.key.as_str()).collect();
        assert_eq!(keys, ["q1"]);
    }

    #[test]
    fn the_plan_goes_over_the_wire_and_back() {
        let mut p = Plan::default();
        add(&mut p, "tab\there", &["12"]);
        p.step(asked("a\nb")).unwrap();
        p.step(Event::Answer("q1".into(), "yes\\no".into()))
            .unwrap();
        p.step(Event::Decline("p1".into())).unwrap();
        let sent = format!("s\t10 11\n{}", p.encode());
        assert_eq!(tasks_of(&sent), [10, 11]);
        assert!(tasks_of("").is_empty() && tasks_of("s\t\n").is_empty());
        let q = Plan::decode(&sent);
        assert_eq!(q.proposals, p.proposals);
        assert_eq!(q.questions, p.questions);
    }

    #[test]
    fn the_body_of_add_round_trips() {
        let b = add_body("t", &["a".into(), "b".into()], &["5".into()], "d1\n\nd2");
        let Event::Add {
            title,
            tags,
            after,
            desc,
        } = parse_add(&b).unwrap()
        else {
            panic!()
        };
        assert_eq!(
            (title.as_str(), tags, after, desc.as_str()),
            (
                "t",
                vec!["a".into(), "b".into()],
                vec!["5".into()],
                "d1\n\nd2"
            )
        );
        assert!(parse_add("tag: x").is_err());
    }

    #[test]
    fn the_commit_writes_the_standing_proposals_in_order_and_the_answers() {
        let mut doc = Document::parse("## [todo] goal\n`10`\n\nBody.\n");
        let mut p = Plan::default();
        add(&mut p, "one", &["10"]);
        add(&mut p, "two", &["p1"]);
        add(&mut p, "dropped", &[]);
        p.step(Event::Decline("p3".into())).unwrap();
        p.step(asked("which db?")).unwrap();
        p.step(asked("never answered")).unwrap();
        p.step(Event::Answer("q1".into(), "sqlite".into())).unwrap();
        let (msg, ids) = write(&mut doc, &Others::default(), &p, &[10], 100).unwrap();
        assert_eq!(ids, [100, 101, 102]);
        assert!(msg.starts_with("created 2"), "{msg}");
        let text = doc.render();
        assert!(
            text.contains("## [todo] one\n`100` `ui`\\\n`<10`\n\nline one line two"),
            "{text}"
        );
        assert!(
            text.contains("## [todo] two\n`101` `ui`\\\n`<100`"),
            "{text}"
        );
        assert!(!text.contains("dropped") && !text.contains("never answered"));
        let goal = &doc.tasks[doc.find(10).unwrap()];
        assert!(goal.notes().is_empty());
        assert!(doc.diagnostics.is_empty());
    }

    fn rework(id: u64, title: &str) -> Rework {
        Rework {
            id,
            title: title.into(),
            tags: vec!["ui".into()],
            after: vec![],
            before: vec![],
            cause: vec![],
            desc: String::new(),
            kind: Kind::Task,
        }
    }

    #[test]
    fn a_reworked_draft_is_replaced_in_the_plan_and_written_at_the_commit() {
        let src = "## [draft] teh thing\n`10`\n\n## [draft] kept\n`11`\n\n## [todo] open\n`12`\n";
        let mut doc = Document::parse(src);
        let mut p = Plan::default();
        assert_eq!(p.step(Event::Prepare(rework(10, "first"))), Ok("10".into()));
        assert!(!p.is_empty());
        add(&mut p, "blocker", &[]);
        add(&mut p, "dropped", &[]);
        let last = Rework {
            after: vec!["p1".into(), "p2".into()],
            before: vec!["12".into()],
            cause: vec!["p1".into(), "12".into()],
            desc: "tab\there".into(),
            kind: Kind::Bug,
            ..rework(10, "the thing")
        };
        p.step(Event::Prepare(last.clone())).unwrap();
        assert_eq!(p.drafts, [last.clone()], "one entry a draft");
        for bad in [
            rework(10, " "),
            Rework {
                after: vec!["p9".into()],
                ..rework(10, "x")
            },
        ] {
            assert!(p.step(Event::Prepare(bad)).is_err());
        }
        // over the wire, both ways
        assert_eq!(Plan::decode(&p.encode()).drafts, p.drafts);
        assert_eq!(parse_prepare(&prepare_body(&last)).unwrap(), last);
        // a task that is no draft any more is left alone
        p.step(Event::Prepare(rework(12, "not mine"))).unwrap();
        p.step(Event::Decline("p2".into())).unwrap();
        let (msg, ids) = write(&mut doc, &Others::default(), &p, &[10], 100).unwrap();
        assert_eq!(ids, [100, 10], "{msg}");
        assert!(
            msg.contains("prepared 10") && msg.contains("12 is no draft"),
            "{msg}"
        );
        let text = doc.render();
        assert!(
            text.contains("## [todo] the thing\n`10` `!bug` `ui`\\\n`<100` `>12` `^100` `^12`\n"),
            "{text}"
        );
        assert!(text.contains("A: Original wording: teh thing"), "{text}");
        assert!(text.contains("## [draft] kept") && text.contains("## [todo] open"));
    }

    #[test]
    fn every_answered_question_becomes_a_closed_question_of_the_task_it_names() {
        let src = "## [todo] goal\n`10` `ui`\n\nBody.\n\n## [done] old\n`5` `cli`\\\n`<4`\\\n`@1234567`\n\n## [done] older\n`4`\n";
        let mut doc = Document::parse(src);
        let mut p = Plan::default();
        add(&mut p, "one", &[]);
        let ask = |text: &str, planned| {
            Event::Ask(Question {
                text: text.into(),
                options: vec![
                    Choice {
                        label: "sqlite (Recommended)".into(),
                        desc: "a file".into(),
                    },
                    Choice {
                        label: "none".into(),
                        desc: String::new(),
                    },
                ],
                planned,
                ..Question::default()
            })
        };
        for (text, planned) in [
            (
                "Task 5: It has no store. Which db does it get? It stays. (from ^4, ^p1, ^77)",
                true,
            ),
            ("Now or later?", true),
            ("p1: API or cli?", true),
            ("Go on?", false),
            ("Not answered?", true),
        ] {
            p.step(ask(text, planned)).unwrap();
        }
        for (key, said) in [
            ("q1", "sqlite,\n\nmy own words"),
            ("q2", "now"),
            ("q3", "cli"),
            ("q4", "yes"),
        ] {
            p.step(Event::Answer(key.into(), said.into())).unwrap();
        }
        // the cli reads the plan of the server
        let p = Plan::decode(&p.encode());
        let (msg, ids) = write(&mut doc, &Others::default(), &p, &[10], 100).unwrap();
        assert!(
            msg.ends_with(", no task 77 to name as a cause, questions 103 102 101"),
            "{msg}"
        );
        assert_eq!(ids, [100, 103, 102, 101]);
        let text = doc.render();
        let first = "## [done] which db does it get?\n`103` `!question` `cli`\\\n`^4` `^100`\n\nTask 5: It has no store. Which db does it get? It stays. (from ^4, ^p1, ^77)\n\n* sqlite (Recommended): a file\n* none\n\n<details><summary>C</summary>\n\nC: sqlite,\n\n   my own words\n\n</details>\n\n## [done] now or later?\n`102` `!question` `ui`\\\n`^10`\n";
        assert!(text.contains(first), "{text}");
        assert!(text.contains("## [done] API or cli?\n`101` `!question` `ui`\\\n`^10`\n"));
        assert!(text.contains("## [todo] goal\n`10` `ui`\\\n`<102`\n\nBody."));
        assert!(
            text.contains("## [todo] one\n`100` `ui`\\\n`<101`\n"),
            "{text}"
        );
        assert!(
            text.contains("## [done] old\n`5` `cli`\\\n`<4` `<103`\\\n`@1234567`\n"),
            "{text}"
        );
        assert!(!text.contains("Go on") && !text.contains("Not answered"));
        assert!(Document::parse(&text).diagnostics.is_empty());
    }

    #[test]
    fn the_end_a_plan_chose_may_change_and_is_no_task() {
        let mut p = Plan::default();
        let q = Question {
            text: "How does it end?".into(),
            header: "end session ".into(),
            planned: true,
            ..Question::default()
        };
        p.step(Event::Ask(q.clone())).unwrap();
        p.step(Event::Answer("q1".into(), "close".into())).unwrap();
        assert!(p.questions[0].may_change() && !p.questions[0].ends());
        let after = Question {
            planned: false,
            ..q
        };
        assert!(after.ends() && !after.may_change());
        // the cli that writes the plan reads it from the server
        let p = Plan::decode(&p.encode());
        assert!(p.questions[0].asks_end() && p.questions[0].planned);
        let mut doc = Document::parse("## [todo] goal\n`10`\n");
        let (msg, ids) = write(&mut doc, &Others::default(), &p, &[10], 100).unwrap();
        assert_eq!((msg.as_str(), ids), ("created 0", vec![]));
        assert_eq!(doc.tasks.len(), 1);
    }

    #[test]
    fn a_cause_is_no_part_of_the_title_and_not_what_a_question_is_about() {
        assert_eq!(causes("Which (from ^12, ^p3)? 5^2 ^x"), ["12", "p3", "2"]);
        for (text, left) in [
            ("Which db? (from ^12)", "Which db?"),
            (
                "Which db (sqlite, or none)? ^p1",
                "Which db (sqlite, or none)?",
            ),
            ("Which (^1) db?", "Which db?"),
        ] {
            assert_eq!(without_causes(text), left);
        }
        let doc = Document::parse("## [todo] a\n`1`\n\n## [todo] b\n`2`\n");
        assert_eq!(asked_of("Which? (from ^2)", &[1], &[], &doc), [1]);
        assert_eq!(asked_of("Task 2: which? (from ^1)", &[1], &[], &doc), [2]);
    }

    #[test]
    fn a_question_that_names_no_task_is_about_every_open_one_of_the_session() {
        let mut p = Plan::default();
        p.step(asked("What now")).unwrap();
        p.step(Event::Answer("q1".into(), "a".into())).unwrap();
        let mut doc = Document::parse(
            "## [todo] a\n`1` `ui`\n\n## [todo] b\n`2` `cli`\n\n## [done] c\n`3` `old`\n\n## [todo] other\n`4`\n",
        );
        let (_, ids) = write(&mut doc, &Others::default(), &p, &[1, 2, 3], 200).unwrap();
        let of = |id: u64| &doc.tasks[doc.find(id).unwrap()];
        assert_eq!((&of(1).blocked_by, &of(2).blocked_by), (&ids, &ids));
        assert!(of(3).blocked_by.is_empty() && of(4).blocked_by.is_empty());
        assert_eq!(of(ids[0]).tags, ["ui", "cli"]);
    }

    #[test]
    fn a_question_of_a_session_with_no_task_is_about_the_first_new_one() {
        let mut p = Plan::default();
        p.step(asked("What now")).unwrap();
        p.step(Event::Answer("q1".into(), "a".into())).unwrap();
        // with no task at all it is written alone
        let mut doc = Document::parse("## [todo] other\n`1`\n");
        let (_, ids) = write(&mut doc, &Others::default(), &p, &[], 200).unwrap();
        assert_eq!(doc.tasks[doc.find(ids[0]).unwrap()].title, "what now");
        add(&mut p, "new", &[]);
        let mut doc = Document::parse("## [todo] other\n`1`\n");
        let (_, ids) = write(&mut doc, &Others::default(), &p, &[], 200).unwrap();
        assert_eq!(doc.tasks[doc.find(ids[0]).unwrap()].blocked_by, [ids[1]]);
        // nothing else is there: it came from the planning of the new task
        assert_eq!(doc.tasks[doc.find(ids[1]).unwrap()].causes, [ids[0]]);
    }

    #[test]
    fn a_saved_plan_is_shown_with_the_tasks_that_were_changed() {
        let doc = crate::tfmd::parser::Document::parse("## [todo] a\n`1`\n\n## [todo] b\n`2`\n");
        let text = format!("1 {}\n2 0\n3 0\n\n# do\n\nit", doc.tasks[0].mark());
        let files = vec![("x".into(), doc)];
        let (tasks, changed, plan) = shown(&text, &crate::tfmd::World { files });
        assert_eq!(tasks, ["1", "2", "3"]);
        // 2 has other words now, 3 is gone
        assert_eq!(changed, ["2", "3"]);
        assert_eq!(plan, "# do\n\nit");
    }

    #[test]
    fn the_arguments_become_commands() {
        let no = || Ok(String::new());
        let c = |v: &[&str]| parse(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>(), no);
        let Cmd::Send(m, path, body, tags) =
            c(&["add", "5", "a title", "-t", "ui", "--after", "p1"]).unwrap()
        else {
            panic!()
        };
        assert_eq!((m, path.as_str()), ("POST", "/plan/5/add"));
        assert_eq!(body, "title: a title\ntag: ui\nafter: p1\n\n");
        assert_eq!(tags, ["ui"]);
        assert_eq!(c(&["commit", "5"]).unwrap(), Cmd::Commit("5".into()));
        // the plan of the Claude Code session that asks
        assert_eq!(c(&["commit", "-"]).unwrap(), Cmd::Commit("-".into()));
        let Cmd::Send(_, path, body, _) = c(&[
            "prepare", "5", "7", "--title", "a b", "-t", "x", "y", "--before", "3", "--bug",
        ])
        .unwrap() else {
            panic!()
        };
        assert_eq!(path, "/plan/5/prepare");
        let d = parse_prepare(&body).unwrap();
        assert_eq!((d.id, d.title.as_str(), d.kind), (7, "a b", Kind::Bug));
        assert_eq!(
            (d.tags, d.before),
            (vec!["x".into(), "y".into()], vec!["3".into()])
        );
        assert_eq!(c(&["changes", "0"]).unwrap(), Cmd::Changes(0));
        assert_eq!(c(&["show", "5"]).unwrap(), Cmd::Show(5));
        assert!(matches!(c(&["check", "-"]), Ok(Cmd::Check(_))));
        assert!(c(&["check", "/no/such/plan"]).is_err() && c(&["check"]).is_err());
        assert_eq!(c(&["guess", "-"]).unwrap(), Cmd::Guess("-".into()));
        assert_eq!(c(&["groomed", "7"]).unwrap(), Cmd::Groomed("7".into()));
        let fits = "a".repeat(crate::task::TITLE);
        let long = format!("{fits}a");
        assert!(c(&["add", "5", &fits]).is_ok());
        assert!(c(&["prepare", "5", "7", "--title", &fits]).is_ok());
        for bad in [
            &["add"][..],
            &["add", "x", "t"],
            &["add", "5", "a", "b"],
            &["ask", "5", "a question with no options"],
            &["prepare", "5", "7"],
            &["prepare", "5", "x", "--title", "t"],
            &["prepare", "5", "7", "--title", "t", "--first"],
            &["add", "5", &long],
            &["prepare", "5", "7", "--title", &long],
            &["go"],
            &[],
        ] {
            assert!(c(bad).is_err(), "{bad:?}");
        }
    }
}
