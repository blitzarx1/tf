//! The look at tasks before anybody plans them (`Point::Groom`): the owner opened the list of `▶ plan`,
//! and the session hooks of this point run on the tasks. There is no session yet, so what they say waits
//! here, by the tasks as they are written now, and goes to the session of the play that follows.
//!
//! What a call reads is chosen by rule, and what it answers is read by rule: a model, a tag or a task that
//! does not exist is dropped. The recommendation only marks a model, the guess of tags and links is a hint
//! for the agent that plans (`tf plan guess`).

use crate::models::{self, Model};
use crate::service::{cut, Said};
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
fn closest<'a>(tasks: &[Card], others: &'a [Card]) -> Vec<&'a Card> {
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
    all.into_iter().take(CLOSE).map(|(_, o)| o).collect()
}

impl Input {
    /// The text of the call.
    pub fn text(&self) -> String {
        let head = |c: &Card| {
            let tags = match c.tags.is_empty() {
                true => String::new(),
                false => format!(" (tags: {})", c.tags.join(", ")),
            };
            format!("{} [{}] {}{tags}", c.id, c.state, c.title)
        };
        let full = |c: &Card| format!("\n## {}\n\n{}\n", head(c), c.text.trim());
        let row = |c: &Card| format!("* {}\n", head(c));
        let tag = |(name, desc): (&String, &String)| match desc.is_empty() {
            true => format!("* {name}\n"),
            false => format!("* {name}: {desc}\n"),
        };
        let close = closest(&self.tasks, &self.others);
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
            ("The tags", self.tags.iter().map(tag).collect(), MOST_TAGS),
            (
                "The tasks that are close to them",
                close.into_iter().map(row).collect::<String>(),
                MOST_CLOSE,
            ),
        ];
        let mut out = format!("point: groom\n\n{}", models::text());
        for (name, text, most) in parts {
            if !text.is_empty() {
                out.push_str(&format!("\n# {name}\n{}\n", cut(&text, most)));
            }
        }
        out
    }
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
            // a model writes an id as a number or as a text
            let number = |v: &Value| v.as_u64().or_else(|| v.as_str()?.trim().parse().ok());
            let id = number(&v["id"]).filter(|id| ids.contains(id))?;
            let list = |key: &str| v[key].as_array().cloned().unwrap_or_default();
            let links = |key: &str| {
                let all: BTreeSet<u64> = list(key).iter().filter_map(number).collect();
                let all = all.into_iter().filter(|x| *x != id && task(*x));
                all.take(5).collect::<Vec<u64>>()
            };
            let mut tags: Vec<String> = Vec::new();
            for t in list("tags").iter().filter_map(Value::as_str) {
                if tag(t) && !tags.iter().any(|x| x == t) && tags.len() < 5 {
                    tags.push(t.into());
                }
            }
            let guess = Guess {
                id,
                tags,
                after: links("after"),
                before: links("before"),
                cause: links("cause"),
            };
            let empty = Guess {
                id,
                ..Guess::default()
            };
            (guess != empty).then_some(guess)
        };
        let all = v["tasks"].as_array().cloned().unwrap_or_default();
        all.iter().filter_map(one).collect()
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
            let all = closest(&i.tasks, &i.others);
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
}
