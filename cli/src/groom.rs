//! The look at tasks before anybody plans them (`Point::Groom`): the owner opened the list of `plan`,
//! and the session hooks of this point run on the tasks. There is no session yet, so what they say waits
//! here, by the tasks as they are written now, and goes to the session of the play that follows.
//!
//! What a call reads is chosen by rule, and what it answers is read by rule: a model, a tag or a task that
//! does not exist is dropped. The recommendation only marks a model, the guess of tags and links is a hint
//! for the agent that plans (`tf plan guess`).
//!
//! The grooming of one task (`Point::Grooming`) is here too: what its call reads (`Task`) and how its answer is
//! read (`Groomed`), whole or while it is written.

use crate::models::{self, Model};
use crate::plan::Rework;
use crate::service::{cut, Said};
use crate::session_hook::MOST;
use crate::task::fit_title;
use crate::tfmd::parser::Kind;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// The hook whose answer is a recommendation.
pub const MODELS: &str = "models";

/// The most characters of each part of what a call reads: together less than what a call may read.
const MOST_TASKS: usize = 12_000;
const MOST_BLOCKERS: usize = 3_000;
const MOST_TAGS: usize = 9_000;
const MOST_CLOSE: usize = 4_000;
/// How many close tasks it reads.
const CLOSE: usize = 20;
/// How many of them the call about one task reads with the beginning of their text: a title alone rarely
/// says that one task builds on another.
const TOLD: usize = 8;
/// The most characters they take there.
const MOST_TOLD: usize = 6_000;

/// A model for the work, and why.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum For {
    Planning,
    Implementation,
}

impl For {
    fn starts(self) -> &'static str {
        match self {
            For::Planning => "for the planning: ",
            For::Implementation => "for the implementation: ",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Advice {
    pub model: &'static str,
    pub size: String,
    pub why: String,
}

impl Advice {
    /// The recommendation in the answer of the hook `models`; None when it is not one, or names a model
    /// that is not in the list.
    pub fn read(answer: &str) -> Option<Advice> {
        let v = object(answer)?;
        let model = models::find(v["model"].as_str()?)?;
        let size = v["size"].as_str()?.trim().to_lowercase();
        let why: Vec<&str> = v["why"].as_str()?.split_whitespace().collect();
        let known = ["small", "medium", "large"].contains(&size.as_str());
        (known && !why.is_empty()).then(|| Advice {
            model: model.id,
            size,
            why: cut(&why.join(" "), 120),
        })
    }

    /// The words a session keeps of it and shows; `of` reads them back.
    pub fn line(&self, what: For) -> String {
        let name = models::find(self.model).map_or(self.model, |m| m.name);
        format!("{}{name} · {} · {}", what.starts(), self.size, self.why)
    }

    /// The recommendation of a line, when it is one for `what`.
    pub fn of(line: &str, what: For) -> Option<Advice> {
        let mut parts = line.strip_prefix(what.starts())?.splitn(3, " · ");
        let name = parts.next()?;
        let model: &Model = models::ALL.iter().find(|m| m.name == name)?;
        Some(Advice {
            model: model.id,
            size: parts.next()?.into(),
            why: parts.next()?.into(),
        })
    }

    pub fn json(&self) -> Value {
        json!({"model": self.model, "size": self.size, "why": self.why})
    }
}

/// The JSON object of an answer, whatever stands around it.
fn object(answer: &str) -> Option<Value> {
    let object = answer.get(answer.find('{')?..=answer.rfind('}')?)?;
    serde_json::from_str(object).ok()
}

/// A task as a call reads it, and as the guess names it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Card {
    pub id: u64,
    pub title: String,
    /// The word of its state.
    pub state: String,
    pub tags: Vec<String>,
    pub text: String,
    /// The last word on it: the answer of a question, else the last note of an agent.
    pub note: String,
}

impl Card {
    /// `5 [done] the login (tags: live)`.
    fn head(&self) -> String {
        let tags = match self.tags.is_empty() {
            true => String::new(),
            false => format!(" (tags: {})", self.tags.join(", ")),
        };
        format!("{} [{}] {}{tags}", self.id, self.state, self.title)
    }

    /// Its head, and the beginning of its text and of its note.
    fn short(&self) -> String {
        let mut out = format!("\n## {}\n", self.head());
        for text in [&self.text, &self.note] {
            if !text.trim().is_empty() {
                out.push_str(&format!("\n{}\n", cut(text.trim(), 450)));
            }
        }
        out
    }
}

/// A line for each tag, with what it means.
fn tag_rows(tags: &BTreeMap<String, String>) -> String {
    let one = |(name, desc): (&String, &String)| match desc.is_empty() {
        true => format!("* {name}\n"),
        false => format!("* {name}: {desc}\n"),
    };
    tags.iter().map(one).collect()
}

/// The parts of what a call reads, each under its name and cut to its length; an empty one is left out.
fn parts_text(parts: &[(&str, String, usize)]) -> String {
    let some = parts.iter().filter(|p| !p.1.trim().is_empty());
    some.map(|(name, text, most)| format!("\n# {name}\n{}\n", cut(text, *most)))
        .collect()
}

/// What a call reads about the tasks.
#[derive(Debug, Default)]
pub struct Input {
    pub tasks: Vec<Card>,
    /// The open tasks they are blocked by.
    pub blockers: Vec<Card>,
    /// The tags of the project with what they mean; one with no description is empty.
    pub tags: BTreeMap<String, String>,
    /// The other tasks of the project.
    pub others: Vec<Card>,
}

fn words(card: &Card) -> BTreeSet<String> {
    let text = format!("{} {}", card.title, card.text).to_lowercase();
    let all = text.split(|c: char| !c.is_alphanumeric());
    let all = all.filter(|w| w.chars().count() > 3 && !w.chars().all(|c| c.is_ascii_digit()));
    all.map(String::from).collect()
}

/// The tasks that share the most words with `tasks`, the newest first among equals. A word that is in more
/// than a fifth of a long list says nothing and does not count.
fn closest<'a>(tasks: &[Card], others: &'a [Card], most: usize) -> Vec<&'a Card> {
    let mine: BTreeSet<String> = tasks.iter().flat_map(words).collect();
    let theirs: Vec<(&Card, BTreeSet<String>)> = others.iter().map(|o| (o, words(o))).collect();
    let mut seen: HashMap<&str, usize> = HashMap::new();
    for w in theirs.iter().flat_map(|(_, w)| w) {
        *seen.entry(w).or_default() += 1;
    }
    let tells = |w: &&String| others.len() < 20 || seen[w.as_str()] * 5 <= others.len();
    let score = |w: &BTreeSet<String>| w.intersection(&mine).filter(tells).count();
    let mut all: Vec<(usize, &Card)> = theirs.iter().map(|(o, w)| (score(w), *o)).collect();
    all.retain(|(n, _)| *n > 0);
    all.sort_by_key(|(n, o)| std::cmp::Reverse((*n, o.id)));
    all.into_iter().take(most).map(|(_, o)| o).collect()
}

impl Input {
    /// The text of the call.
    pub fn text(&self) -> String {
        let full = |c: &Card| format!("\n## {}\n\n{}\n", c.head(), c.text.trim());
        let row = |c: &Card| format!("* {}\n", c.head());
        let close = closest(&self.tasks, &self.others, CLOSE);
        let parts = [
            (
                "The tasks",
                self.tasks.iter().map(full).collect(),
                MOST_TASKS,
            ),
            (
                "What blocks them",
                self.blockers.iter().map(row).collect(),
                MOST_BLOCKERS,
            ),
            ("The tags", tag_rows(&self.tags), MOST_TAGS),
            (
                "The tasks that are close to them",
                close.into_iter().map(row).collect::<String>(),
                MOST_CLOSE,
            ),
        ];
        format!("point: groom\n\n{}{}", models::text(), parts_text(&parts))
    }
}

/// The hook that grooms a task.
pub const GROOM: &str = "groom";

/// What the call that grooms one task reads.
#[derive(Debug, Default)]
pub struct Task {
    pub task: Card,
    /// The type it has now.
    pub kind: Kind,
    /// Its last answer, and what the owner said to it.
    pub last: String,
    pub words: String,
    /// The tasks it is linked with, in any state: what blocks it, what it blocks and where it came from.
    pub blockers: Vec<Card>,
    pub blocks: Vec<Card>,
    pub causes: Vec<Card>,
    pub tags: BTreeMap<String, String>,
    /// The other tasks of the project.
    pub others: Vec<Card>,
}

impl Task {
    /// The text of the call that grooms it.
    pub fn text(&self) -> String {
        self.text_at("grooming")
    }

    /// The text of a call at `point`.
    pub fn text_at(&self, point: &str) -> String {
        let mine = std::slice::from_ref(&self.task);
        let row = |c: &Card| format!("* {}\n", c.head());
        let short = |all: &[Card]| all.iter().map(Card::short).collect::<String>();
        let close = closest(mine, &self.others, CLOSE);
        // an id is the time a task was written: the ones closed after it are what the project did meanwhile
        let since = |c: &&Card| c.id > self.task.id && c.state == "done";
        let since: Vec<Card> = match self.task.state.as_str() {
            "backlog" => self.others.iter().filter(since).cloned().collect(),
            _ => Vec::new(),
        };
        let since = closest(mine, &since, 8);
        let own = format!("\n## {}\n\n{}\n", self.task.head(), self.task.text.trim());
        let parts = [
            ("The task", own, 7_000),
            ("Your last answer", self.last.clone(), 3_500),
            ("What the owner says to it", self.words.clone(), 3_000),
            ("What blocks it", short(&self.blockers), 2_500),
            ("What it blocks", short(&self.blocks), 2_000),
            ("Where it came from", short(&self.causes), 1_000),
            ("The tags", tag_rows(&self.tags), 6_000),
            (
                "Done since it was written",
                since.into_iter().map(Card::short).collect(),
                3_500,
            ),
        ];
        let mut out = format!(
            "point: {point}\nstate: {}\ntype: {}\n{}",
            self.task.state,
            self.kind.name(),
            parts_text(&parts)
        );
        let (told, named) = close.split_at(close.len().min(TOLD));
        let told: String = told.iter().map(|c| c.short()).collect();
        let named: String = named.iter().map(|c| row(c)).collect();
        // the last part takes what the others leave of the call, its name with it
        let left = MOST.saturating_sub(out.chars().count() + 100);
        let close = format!("{told}\n{named}");
        let part = ("The tasks that are close to it", close, MOST_TOLD.min(left));
        out.push_str(&parts_text(&[part]));
        out
    }
}

/// What the owner has to say before the work can be planned, with the answers the model offers, if any.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Open {
    pub question: String,
    pub options: Vec<String>,
}

/// What a grooming says of a task. While the answer is written the texts that are not there yet are empty.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Groomed {
    pub links: Guess,
    pub title: String,
    pub desc: String,
    /// The type that fits it, a proposal only; None when the answer names none.
    pub kind: Option<Kind>,
    /// Where a task of the backlog should go: `keep`, `todo` or `rip`; empty when it does not say.
    pub verdict: String,
    pub why: String,
    pub open: Vec<Open>,
}

/// The hook that proposes the title, the tags and the links of a task that is typed.
pub const PROPOSE: &str = "propose";

/// A link that `propose` advises: the option of `tf new` that writes it, and how sure the model is, in percent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tie {
    pub id: u64,
    pub link: &'static str,
    pub sure: u8,
}

/// The most links that `propose` advises.
const TIES: usize = 5;

/// Why the answer of a grooming is not used.
pub const NOT_GROOMED: &str = "its answer has no title and description";

impl Groomed {
    /// The whole answer about the task `id`; None when it is not one.
    pub fn read(
        answer: &str,
        id: u64,
        tag: impl Fn(&str) -> bool,
        task: impl Fn(u64) -> bool,
    ) -> Option<Groomed> {
        let all = Groomed::of(&object(answer)?, id, tag, task);
        (!all.title.is_empty() && !all.desc.is_empty()).then_some(all)
    }

    /// What the hook `propose` says of a task that is not written yet, with its links, the surest first; None when
    /// there is no title.
    pub fn proposed(
        answer: &str,
        tag: impl Fn(&str) -> bool,
        task: impl Fn(u64) -> bool,
    ) -> Option<(Groomed, Vec<Tie>)> {
        let v = object(answer)?;
        let mut links: Vec<Tie> = Vec::new();
        for l in v["links"].as_array().into_iter().flatten() {
            let link = ["after", "before", "cause"].into_iter();
            let link = link.into_iter().find(|x| l["as"] == *x);
            // a task has one link with another one
            let id = number(&l["id"]).filter(|x| task(*x) && !links.iter().any(|t| t.id == *x));
            if let (Some(id), Some(link)) = (id, link) {
                let sure = l["sure"].as_f64().unwrap_or(0.0).clamp(0.0, 100.0);
                let sure = sure.round() as u8;
                links.push(Tie { id, link, sure });
            }
        }
        // equal ones stay in the order they were said
        links.sort_by_key(|l| std::cmp::Reverse(l.sure));
        links.truncate(TIES);
        let all = Groomed::of(&v, 0, tag, task);
        (!all.title.is_empty()).then_some((all, links))
    }

    /// What is complete of an answer that is still written.
    pub fn unfinished(
        answer: &str,
        id: u64,
        tag: impl Fn(&str) -> bool,
        task: impl Fn(u64) -> bool,
    ) -> Groomed {
        Groomed::of(&complete(answer).unwrap_or_default(), id, tag, task)
    }

    fn of(v: &Value, id: u64, tag: impl Fn(&str) -> bool, task: impl Fn(u64) -> bool) -> Groomed {
        let line = |v: &Value, most: usize| {
            let words: Vec<&str> = v.as_str().unwrap_or("").split_whitespace().collect();
            cut(&words.join(" "), most)
        };
        let title = line(&v["title"], 200);
        let verdict = v["verdict"].as_str().unwrap_or("");
        let open = v["open"].as_array().into_iter().flatten();
        Groomed {
            links: Guess::of(v, id, &tag, &task),
            title: fit_title(
                &title.trim_start_matches(['#', ' ', '-']).replace("```", ""),
                "",
            ),
            desc: safe(v["description"].as_str().unwrap_or("")),
            kind: match v["type"].as_str() {
                Some("task") => Some(Kind::Task),
                Some("bug") => Some(Kind::Bug),
                Some("question") => Some(Kind::Question),
                _ => None,
            },
            verdict: match verdict {
                "keep" | "todo" | "rip" => verdict.into(),
                _ => String::new(),
            },
            why: line(&v["why"], 400),
            open: open
                .map(|q| {
                    // a question with no options may be a plain text
                    let plain = q.is_string();
                    let options = q["options"].as_array().into_iter().flatten();
                    let options = options.map(|o| line(o, 100)).filter(|o| !o.is_empty());
                    let options: Vec<String> = options.take(4).collect();
                    Open {
                        question: line(if plain { q } else { &q["question"] }, 200),
                        // one option is no choice
                        options: Some(options).filter(|o| o.len() > 1).unwrap_or_default(),
                    }
                })
                .filter(|q| !q.question.is_empty())
                .take(3)
                .collect(),
        }
    }

    /// The whole of it for the agent that plans the task, which has the type `kind`; `title` names a task.
    pub fn text(&self, kind: Kind, title: impl Fn(u64) -> String) -> String {
        let mut out = format!(
            "## {} {}\n\ntype: {}",
            self.links.id,
            self.title,
            kind.name()
        );
        if let Some(fits) = self.kind.filter(|k| *k != kind) {
            out += &format!(" (`{}` may fit it better)", fits.name());
        }
        out.push('\n');
        let links = |ids: &[u64]| {
            let one = |id: &u64| format!("{id} {}", title(*id));
            ids.iter().map(one).collect::<Vec<_>>().join(", ")
        };
        for (name, all) in [
            ("tags", self.links.tags.join(", ")),
            ("blocked by", links(&self.links.after)),
            ("blocks", links(&self.links.before)),
            ("caused by", links(&self.links.cause)),
            ("why", self.why.clone()),
        ] {
            if !all.is_empty() {
                out += &format!("{name}: {all}\n");
            }
        }
        for o in &self.open {
            let options = match o.options.is_empty() {
                true => String::new(),
                false => format!(" ({})", o.options.join(" | ")),
            };
            out += &format!("open: {}{options}\n", o.question);
        }
        out + &format!("\n{}\n", self.desc)
    }

    /// The rework of the task as a plan has it. The title it has now, `was`, stands until there is a new one, and
    /// its type is `kind`, whatever the answer proposes: the owner changes it.
    pub fn rework(&self, was: &str, kind: Kind) -> Rework {
        let names = |ids: &[u64]| ids.iter().map(u64::to_string).collect::<Vec<_>>();
        let title = match self.title.is_empty() {
            true => was,
            false => &self.title,
        };
        Rework {
            id: self.links.id,
            title: title.into(),
            tags: self.links.tags.clone(),
            after: names(&self.links.after),
            before: names(&self.links.before),
            cause: names(&self.links.cause),
            desc: self.desc.clone(),
            kind,
        }
    }
}

/// `text` as the description of a task may be: a heading would start another task and a fold is made by the cli
/// only, so outside of a code block a heading becomes a bold line and the tags of a fold go.
pub fn safe(text: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut code = false;
    for l in text.trim().lines() {
        let line = l.trim_start();
        if line.starts_with("```") {
            code = !code;
        }
        let head = line.trim_start_matches('#');
        let fold = ["<details", "</details", "<summary", "</summary"];
        if code || !(line.starts_with('#') && head.starts_with(' ')) {
            if code || !fold.iter().any(|f| line.starts_with(f)) {
                out.push(l.into());
            }
        } else if !head.trim().is_empty() {
            out.extend([String::new(), format!("**{}**", head.trim()), String::new()]);
        }
    }
    // a block that is not closed would take the next task into it
    if code {
        out.push("```".into());
    }
    out.join("\n").trim().to_string()
}

/// The JSON object that an unfinished answer holds so far: up to the last value that is complete. An item of a
/// list counts once it is closed, or a comma or the end of the list follows it.
fn complete(answer: &str) -> Option<Value> {
    let text = &answer[answer.find('{')?..];
    // the brackets that are open, and where the text may be cut with the ones that are open there
    let (mut open, mut good): (Vec<char>, (usize, Vec<char>)) = Default::default();
    let (mut quoted, mut escaped, mut value) = (false, false, false);
    for (i, c) in text.char_indices() {
        let end = i + c.len_utf8();
        if quoted {
            match c {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => {
                    quoted = false;
                    // the name of a value is none
                    if value || open.last() == Some(&']') {
                        good = (end, open.clone());
                    }
                }
                _ => {}
            }
            continue;
        }
        match c {
            '"' => quoted = true,
            ':' => value = true,
            ',' => {
                good = (i, open.clone());
                value = false;
            }
            '{' | '[' => {
                open.push(if c == '{' { '}' } else { ']' });
                good = (end, open.clone());
                value = false;
            }
            '}' | ']' => {
                open.pop();
                good = (end, open.clone());
                if open.is_empty() {
                    break;
                }
            }
            _ => {}
        }
    }
    let close: String = good.1.iter().rev().collect();
    serde_json::from_str(&format!("{}{close}", &text[..good.0])).ok()
}

/// A model writes an id as a number or as a text.
fn number(v: &Value) -> Option<u64> {
    v.as_u64().or_else(|| v.as_str()?.trim().parse().ok())
}

/// The guessed tags and links of one task.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Guess {
    pub id: u64,
    pub tags: Vec<String>,
    pub after: Vec<u64>,
    pub before: Vec<u64>,
    pub cause: Vec<u64>,
}

impl Guess {
    pub fn is_empty(&self) -> bool {
        self.tags.is_empty()
            && self.after.is_empty()
            && self.before.is_empty()
            && self.cause.is_empty()
    }

    /// The guesses in the answer of the hook `models`, for the tasks `ids` only: a tag that `tag` does not
    /// know, a task that `task` does not know and a link of a task to itself are dropped.
    pub fn read(
        answer: &str,
        ids: &[u64],
        tag: impl Fn(&str) -> bool,
        task: impl Fn(u64) -> bool,
    ) -> Vec<Guess> {
        let v = object(answer).unwrap_or_default();
        let one = |v: &Value| {
            let id = number(&v["id"]).filter(|id| ids.contains(id))?;
            let guess = Guess::of(v, id, &tag, &task);
            let empty = Guess {
                id,
                ..Guess::default()
            };
            (guess != empty).then_some(guess)
        };
        let all = v["tasks"].as_array().cloned().unwrap_or_default();
        all.iter().filter_map(one).collect()
    }

    /// The tags and the links in the object `v`, for the task `id`.
    fn of(v: &Value, id: u64, tag: &dyn Fn(&str) -> bool, task: &dyn Fn(u64) -> bool) -> Guess {
        let list = |key: &str| v[key].as_array().cloned().unwrap_or_default();
        // in the order they were said: what is shown while an answer is written never jumps
        let links = |key: &str| {
            let mut all: Vec<u64> = Vec::new();
            for x in list(key).iter().filter_map(number) {
                if x != id && task(x) && !all.contains(&x) && all.len() < 5 {
                    all.push(x);
                }
            }
            all
        };
        let mut tags: Vec<String> = Vec::new();
        for t in list("tags").iter().filter_map(Value::as_str) {
            if tag(t) && !tags.iter().any(|x| x == t) && tags.len() < 5 {
                tags.push(t.into());
            }
        }
        Guess {
            id,
            tags,
            after: links("after"),
            before: links("before"),
            cause: links("cause"),
        }
    }

    /// `tags live, cli · after 5 the login`, on one line; `title` names a task.
    pub fn line(&self, title: impl Fn(u64) -> String) -> String {
        let links = |word: &str, ids: &[u64]| {
            let one = |id: &u64| format!("{id} {}", cut(&title(*id), 50));
            let ids: Vec<String> = ids.iter().map(one).collect();
            (!ids.is_empty()).then(|| format!("{word} {}", ids.join(", ")))
        };
        let tags = (!self.tags.is_empty()).then(|| format!("tags {}", self.tags.join(", ")));
        let all = [
            tags,
            links("after", &self.after),
            links("before", &self.before),
            links("cause", &self.cause),
        ];
        all.into_iter().flatten().collect::<Vec<_>>().join(" · ")
    }
}

/// A look at tasks: the calls of its hooks, and the session it went to.
#[derive(Debug, Clone)]
pub struct Groom {
    pub n: u64,
    /// The tasks, sorted, and the mark each had (`Task::mark`): when one of them was changed the look is of
    /// other tasks.
    pub tasks: Vec<(u64, String)>,
    /// The hooks that still run, by name.
    pub runs: Vec<String>,
    /// What each hook said, in the order they ended.
    pub said: Vec<(String, Result<Said, String>)>,
    /// The session of the play that followed; None while there is none.
    pub session: Option<u64>,
}

impl Groom {
    pub fn ids(&self) -> Vec<u64> {
        self.tasks.iter().map(|t| t.0).collect()
    }

    /// The raw answer of the hook `models`.
    pub fn answer(&self) -> Option<&Result<Said, String>> {
        let of = self.said.iter().find(|(name, _)| name == MODELS);
        of.map(|(_, said)| said)
    }
}

/// Why an answer of the hook `models` is not used.
pub const NO_ADVICE: &str = "its answer names no size, reason and model of the list";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_advised_links_are_the_five_surest_and_a_title_is_cut_at_a_word() {
        let link = |id: u64, link: &str, sure: i64| json!({"id": id, "as": link, "sure": sure});
        let answer = json!({"title": "a title that says far more than the title of a commit may", "links": [
            link(1, "after", 10), link(2, "cause", 60), link(3, "before", 60), link(4, "after", -5), link(5, "after", 90),
            link(6, "nope", 99), link(7, "after", 30), link(5, "cause", 95), link(8, "after", 20)]});
        let (all, links) = Groomed::proposed(&answer.to_string(), |_| true, |_| true).unwrap();
        let got: Vec<_> = links.iter().map(|l| (l.id, l.link, l.sure)).collect();
        let want = [
            (5, "after", 90),
            (2, "cause", 60),
            (3, "before", 60),
            (7, "after", 30),
            (8, "after", 20),
        ];
        assert_eq!(got, want);
        assert_eq!(all.title, "a title that says far more than the title of a");
        assert!(Groomed::proposed("{\"links\":[]}", |_| true, |_| true).is_none());
    }

    const ANSWER: &str = r#"Here: {"size":"Small","model":"claude-sonnet-5-6","why":"one  place","tasks":[
        {"id":7,"tags":["live","magic","live"],"after":[3,99,7],"before":["5"],"cause":[]},
        {"id":8,"tags":["live"]}, {"id":9,"tags":["magic"]}]}"#;

    #[test]
    fn a_recommendation_is_read_and_one_that_names_no_model_of_the_list_is_none() {
        let a = Advice::read(ANSWER).unwrap();
        assert_eq!(
            (a.model, a.size.as_str(), a.why.as_str()),
            ("claude-sonnet-5-6", "small", "one place")
        );
        for bad in [
            "small",
            r#"{"size":"small","model":"gpt","why":"x"}"#,
            r#"{"size":"tiny","model":"claude-sonnet-5-6","why":"x"}"#,
            r#"{"size":"small","model":"claude-sonnet-5-6","why":" "}"#,
        ] {
            assert_eq!(Advice::read(bad), None, "{bad}");
        }
        // the words a session keeps are read back, for their own point only
        let a = Advice {
            why: "a · b".into(),
            ..a
        };
        let line = a.line(For::Implementation);
        assert_eq!(line, "for the implementation: Sonnet 5.6 · small · a · b");
        assert_eq!(Advice::of(&line, For::Implementation), Some(a));
        assert_eq!(Advice::of(&line, For::Planning), None);
    }

    #[test]
    fn a_guess_keeps_the_tags_and_the_tasks_that_exist() {
        let known = |id: u64| [3, 5, 7].contains(&id);
        let all = Guess::read(ANSWER, &[7, 9], |t| t == "live", known);
        assert_eq!(all.len(), 1);
        let one = &all[0];
        assert_eq!((one.id, &one.tags[..]), (7, &["live".to_string()][..]));
        assert_eq!((&one.after[..], &one.before[..]), (&[3][..], &[5][..]));
        let line = one.line(|id| format!("task {id}"));
        assert_eq!(line, "tags live · after 3 task 3 · before 5 task 5");
        assert!(Guess::read("no json", &[7], |_| true, |_| true).is_empty());
    }

    fn card(id: u64, title: &str, text: &str) -> Card {
        Card {
            id,
            title: title.into(),
            state: "done".into(),
            text: text.into(),
            ..Card::default()
        }
    }

    #[test]
    fn a_call_reads_the_closest_tasks_by_their_words_then_the_newest() {
        let mut input = Input {
            tasks: vec![card(9, "the login page forgets the return address", "")],
            others: vec![
                card(1, "the login page", ""),
                card(2, "a login", ""),
                card(3, "a login", ""),
                card(4, "nothing of it", "return address, login page"),
                card(5, "cards", "colours"),
            ],
            ..Input::default()
        };
        let ids = |i: &Input| -> Vec<u64> {
            let all = closest(&i.tasks, &i.others, CLOSE);
            all.iter().map(|c| c.id).collect()
        };
        assert_eq!(ids(&input), [4, 1, 3, 2]);
        // a word of every task says nothing
        input.others = (1..40).map(|i| card(i, "the login", "")).collect();
        input.others.push(card(50, "an address", "login"));
        assert_eq!(ids(&input), [50]);
        input.tags.insert("live".into(), "the page".into());
        let text = input.text();
        assert!(text.starts_with("point: groom\n\n# The models\n"), "{text}");
        assert!(text.contains("\n* live: the page\n") && text.contains("* 50 [done] an address"));
        assert!(!text.contains("What blocks them"));
        // whatever is long in it, a call reads no more than it may
        input.tasks[0].text = "t ".repeat(40_000);
        input.tags = (0..999)
            .map(|i| (format!("tag{i}"), "x".repeat(99)))
            .collect();
        input.blockers = (0..999).map(|i| card(i, "a blocker", "")).collect();
        assert!(input.text().chars().count() <= 30_000);
    }

    const GROOMED: &str = r##"```json
{"tags": ["live", "magic"], "after": [3, 99, 7], "before": ["5"], "cause": [], "title": "the \"login\" page",
 "description": "Why.\n\n## [todo] not a task\n\n* a {b}\n</details>", "type": "bug", "verdict": "rip", "why": "5  did it", "open": [{"question": "which page?", "options": ["the  first", "", "both"]}, "", "why?", {"question": "x", "options": ["one"]}]}
```"##;

    fn known(id: u64) -> bool {
        [3, 5, 7].contains(&id)
    }

    #[test]
    fn a_groomed_task_keeps_what_exists_and_its_text_is_no_other_task() {
        let all = Groomed::read(GROOMED, 7, |t| t == "live", known).unwrap();
        assert_eq!(all.links.tags, ["live"]);
        assert_eq!(
            (&all.links.after[..], &all.links.before[..]),
            (&[3][..], &[5][..])
        );
        assert_eq!(all.title, "the \"login\" page");
        assert_eq!(all.desc, "Why.\n\n\n**[todo] not a task**\n\n\n* a {b}");
        assert_eq!((all.kind, all.verdict.as_str()), (Some(Kind::Bug), "rip"));
        let open: Vec<(&str, usize)> = all
            .open
            .iter()
            .map(|o| (o.question.as_str(), o.options.len()))
            .collect();
        assert_eq!(all.why, "5 did it");
        assert_eq!(open, [("which page?", 2), ("why?", 0), ("x", 0)]);
        assert_eq!(all.open[0].options, ["the first", "both"]);
        for bad in [
            "",
            "no",
            r#"{"title":"x"}"#,
            r#"{"title":" ","description":"x"}"#,
        ] {
            assert_eq!(Groomed::read(bad, 7, |_| true, |_| true), None, "{bad}");
        }
        assert_eq!(safe("a\n```\n## x"), "a\n```\n## x\n```");
    }

    #[test]
    fn an_unfinished_answer_shows_whole_values_only_and_ends_as_the_whole_one() {
        let whole = Groomed::read(GROOMED, 7, |t| t == "live", known).unwrap();
        let mut seen: Vec<Groomed> = Vec::new();
        for (i, _) in GROOMED.char_indices().chain([(GROOMED.len(), ' ')]) {
            let now = Groomed::unfinished(&GROOMED[..i], 7, |t| t == "live", known);
            assert!(now.title.is_empty() || now.title == whole.title, "{now:?}");
            assert!(now.desc.is_empty() || now.desc == whole.desc, "{now:?}");
            assert!(whole.links.tags.starts_with(&now.links.tags));
            assert!(whole.links.after.starts_with(&now.links.after));
            if seen.last() != Some(&now) {
                seen.push(now);
            }
        }
        assert_eq!(seen.last(), Some(&whole));
        // the tags stand before the links, the links before the texts
        assert!(seen[1].links.tags == ["live"] && seen[1].links.after.is_empty());
        assert!(seen[2].links.after == [3] && seen[2].title.is_empty());
        // a number that may go on is no id yet
        assert_eq!(complete(r#"{"after":[3, 17"#), Some(json!({"after": [3]})));
        assert_eq!(complete(r#"{"a":1,"b"#), Some(json!({"a": 1})));
        assert_eq!(complete("no"), None);
        // the proposed type is not the one of the rework
        assert_eq!(seen[1].kind, None);
        assert_eq!(whole.rework("old", Kind::Question).kind, Kind::Question);
        let rework = seen[1].rework("old", Kind::Task);
        assert_eq!((rework.title.as_str(), rework.id), ("old", 7));
    }

    #[test]
    fn a_grooming_reads_the_links_and_what_was_done_since() {
        let mut blocker = card(3, "the login form", "a form");
        blocker.note = "Done with a field.".into();
        let mut t = Task {
            task: card(9, "the login page forgets the address", ""),
            blockers: vec![blocker],
            others: vec![
                card(5, "the login page", ""),
                card(12, "a login page", "New."),
            ],
            ..Task::default()
        };
        t.task.state = "draft".into();
        t.kind = Kind::Bug;
        let text = t.text();
        assert!(
            text.starts_with("point: grooming\nstate: draft\ntype: bug\n\n# The task\n"),
            "{text}"
        );
        assert!(text.contains("## 3 [done] the login form\n\na form\n\nDone with a field."));
        assert!(!text.contains("# Done since") && !text.contains("# Your last"));
        t.task.state = "backlog".into();
        t.words = "shorter".into();
        let text = t.text();
        let since = text.split("# Done since it was written\n").nth(1).unwrap();
        let since = since.split("\n# ").next().unwrap();
        assert!(
            since.contains("## 12 [done]") && !since.contains("## 5 "),
            "{since}"
        );
        assert!(text.contains("# What the owner says to it\nshorter\n"));
        // the closest tasks come with their text, the rest of them as titles
        let close: Vec<Card> = (20..39)
            .map(|i| card(i, "a login page", &format!("text {i}.")))
            .collect();
        let of = Task {
            task: card(9, "the login page forgets the address", ""),
            others: close,
            ..Task::default()
        };
        let text = of.text();
        let close = text
            .split("# The tasks that are close to it\n")
            .nth(1)
            .unwrap();
        assert_eq!(close.matches("\n## ").count(), TOLD, "{close}");
        assert!(close.contains("## 38 [done] a login page\n\ntext 38."));
        assert!(close.contains("\n* 20 [done] a login page\n") && !close.contains("text 20."));
        // whatever is long in it, a call reads no more than it may
        let long = "t ".repeat(40_000);
        (t.task.text, t.last, t.words) = (long.clone(), long.clone(), long);
        let many: Vec<Card> = (10..999)
            .map(|i| card(i, "a login page", "words"))
            .collect();
        (t.blockers, t.blocks, t.causes) = (many.clone(), many.clone(), many.clone());
        t.others = many;
        t.tags = (0..999)
            .map(|i| (format!("t{i}"), "x".repeat(99)))
            .collect();
        assert!(t.text().chars().count() <= 30_000);
    }
}
