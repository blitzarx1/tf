//! The plan of a session while the agent is in plan mode, and `tf plan`: the agent proposes the
//! tasks it derives and asks questions, the owner declines, edits and answers on the live page, and
//! nothing touches `tf.md` until the plan is approved. Then `tf plan commit` writes the proposals
//! that stand and the answers in one batch, under the lock of the file (`tfmd::lock`).
//!
//! The plan lives in the memory of the live server only (`live::State::plans`): never in `.tf.db`,
//! never in a file. A restart of the server loses the plan in progress and the agent proposes it
//! again; `tf.md` is the only place that holds a task.

use crate::session;
use crate::task::{self, NewTask};
use crate::tfmd::parser::Pic;
use std::process::ExitCode;

pub const USAGE: &str =
    "usage: tf plan add <goal> <title> [-t <tag>...] [--after <id|pN>...] [-d <text>|-d -]
       tf plan ask <goal> <text>
       tf plan list <goal>
       tf plan answers <goal>
       tf plan changes <since>
       tf plan commit <goal>
       tf plan discard <goal>
  While the agent is in plan mode nothing is written to tf.md. add proposes a task and ask a
  question: both show on the live page in the session of the goal, where the owner declines or
  edits a proposal and answers a question. They return a key (`p1`, `q1`); --after may name a
  proposal of the same plan by its key.
  list      the proposals and the questions of the plan
  answers   the questions, one per line: key, question, answer (empty while unanswered)
  changes   print the number of the last commit of any project and, in the next line, the ids of
            the tasks that commits of this project wrote since the number <since> (0: all);
            an agent runs it before it ends a plan and after an approval, to see what others wrote
  commit    the plan is approved: the proposals that stand are written to tf.md in one batch under
            the lock of the file, in order, and the owner's answers go to the goal task as a `C:`
            note (or to the first new task when the goal is not written); the plan is then gone
  discard   forget the plan without writing anything
  With no live view running the commands say so and succeed; commit then writes nothing.";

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

/// A question the agent asks the owner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    pub key: String,
    pub text: String,
    pub answer: Option<String>,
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
    Ask(String),
    Answer(String, String),
    Decline(String),
    Restore(String),
    Edit(String, String),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Plan {
    pub proposals: Vec<Proposal>,
    pub questions: Vec<Question>,
    last: (usize, usize),
}

impl Plan {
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
                if tags.iter().any(|t| {
                    t.is_empty()
                        || t.chars().any(char::is_whitespace)
                        || t.chars().all(|c| c.is_ascii_digit())
                }) {
                    return Err("a tag has no spaces and is not all digits");
                }
                for a in &after {
                    let known = a.parse::<u64>().is_ok()
                        || self.proposals.iter().any(|p| &p.key == a && !p.declined);
                    if !known {
                        return Err("--after is a task id or the key of an earlier proposal");
                    }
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
            Event::Ask(text) => {
                if text.trim().is_empty() {
                    return Err("the question is not empty");
                }
                self.last.1 += 1;
                let key = format!("q{}", self.last.1);
                self.questions.push(Question {
                    key: key.clone(),
                    text: text.trim().to_string(),
                    answer: None,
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
        for q in &self.questions {
            out.push_str(&format!(
                "q\t{}\t{}\t{}\n",
                q.key,
                esc(&q.text),
                esc(q.answer.as_deref().unwrap_or(""))
            ));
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
                ["q", key, text, answer] => plan.questions.push(Question {
                    key: key.to_string(),
                    text: unesc(text),
                    answer: Some(unesc(answer)).filter(|a| !a.is_empty()),
                }),
                _ => {}
            }
        }
        plan
    }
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

/// What the cli asks the live to do.
#[derive(Debug, PartialEq)]
enum Cmd {
    /// A request to the server: method, path, body.
    Send(&'static str, String, String),
    Commit(u64),
    Changes(u64),
}

fn goal(s: &str) -> Result<u64, String> {
    s.parse()
        .map_err(|_| format!("`{s}` is not a goal id (the first task of the session)"))
}

fn parse(args: &[String], stdin: impl Fn() -> Result<String, String>) -> Result<Cmd, String> {
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    match a.as_slice() {
        ["add", g, rest @ ..] if !rest.is_empty() => {
            let g = goal(g)?;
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
            Ok(Cmd::Send(
                "POST",
                format!("/plan/{g}/add"),
                add_body(&title, &tags, &after, &desc),
            ))
        }
        ["ask", g, text] => Ok(Cmd::Send(
            "POST",
            format!("/plan/{}/ask", goal(g)?),
            text.to_string(),
        )),
        ["list", g] | ["answers", g] => Ok(Cmd::Send(
            "GET",
            format!("/plan/{}", goal(g)?),
            a[0].to_string(),
        )),
        ["changes", since] => Ok(Cmd::Changes(
            since.parse().map_err(|_| "`since` is a number")?,
        )),
        ["commit", g] => Ok(Cmd::Commit(goal(g)?)),
        ["discard", g] => Ok(Cmd::Send(
            "DELETE",
            format!("/plan/{}", goal(g)?),
            String::new(),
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

/// The batch of `commit`: the standing proposals become tasks (`[todo]`), the answers the `C:`
/// note of the goal task. Returns the message and the ids written.
pub fn write(
    doc: &mut crate::tfmd::parser::Document,
    others: &crate::tfmd::Others,
    plan: &Plan,
    goal: u64,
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
            pic: Pic::Todo,
            first: false,
        };
        let id = task::new_task(doc, &p.title, &n, now, others)?;
        made.push((p.key.clone(), id));
        ids.push(id);
    }
    let answered: Vec<&Question> = plan
        .questions
        .iter()
        .filter(|q| q.answer.is_some())
        .collect();
    let mut msg = format!("created {}", ids.len());
    if !answered.is_empty() {
        let target = if doc.find(goal).is_some() {
            Some(goal)
        } else {
            ids.first().copied()
        };
        match target.and_then(|t| doc.tasks.iter().position(|x| x.id == Some(t))) {
            Some(at) => {
                let text = answered
                    .iter()
                    .map(|q| format!("Q: {}\nA: {}", q.text, q.answer.as_deref().unwrap_or("")))
                    .collect::<Vec<_>>()
                    .join("\n\n");
                task::add_note(&mut doc.tasks[at], 'C', &text);
                msg.push_str(&format!(
                    ", {} answer(s) written to {}",
                    answered.len(),
                    target.unwrap()
                ));
            }
            None => msg.push_str(", the answers have no task to go to: not written"),
        }
    }
    Ok((msg, ids))
}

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
    let root = match session::root() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let Some(port) = session::port() else {
        println!("tf plan: no live view is running, nothing sent");
        return ExitCode::SUCCESS;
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
        Cmd::Send(method, path, body) => {
            let view = (method == "GET").then(|| body.clone());
            let body = if view.is_some() { String::new() } else { body };
            match ask(method, path, body) {
                Ok(None) => {
                    println!("tf plan: no live view is running, nothing sent");
                    ExitCode::SUCCESS
                }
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
                            for q in &plan.questions {
                                println!(
                                    "{} {} -> {}",
                                    q.key,
                                    q.text,
                                    q.answer.as_deref().unwrap_or("(no answer yet)")
                                );
                            }
                        }
                        None => println!("{}", text.trim()),
                    }
                    ExitCode::SUCCESS
                }
                Ok(Some((code, text))) => fail(format!("the live view answered {code}: {text}")),
                Err(e) => fail(e),
            }
        }
        Cmd::Changes(since) => match ask("GET", format!("/changes?since={since}"), String::new()) {
            Ok(Some((200, text))) => {
                print!("{text}");
                ExitCode::SUCCESS
            }
            Ok(None) => ExitCode::SUCCESS,
            Ok(Some((code, text))) => fail(format!("the live view answered {code}: {text}")),
            Err(e) => fail(e),
        },
        Cmd::Commit(g) => {
            // the lock is held from the read of tf.md to its save; the plan is read inside it, so
            // what the owner answered until then is in the batch
            let mut written = vec![];
            let mut sent: Result<(), String> = Ok(());
            let code = task::edit_file("plan commit", |doc, others| {
                let plan = match ask("GET", format!("/plan/{g}"), String::new())? {
                    Some((200, text)) => Plan::decode(&text),
                    Some((code, text)) => {
                        return Err(format!("the live view answered {code}: {text}"))
                    }
                    None => return Err("no live view is running: nothing to commit".into()),
                };
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_secs());
                let (msg, ids) = write(doc, others, &plan, g, now)?;
                written = ids;
                Ok(msg)
            });
            if code != ExitCode::SUCCESS {
                return code;
            }
            let ids: Vec<String> = written.iter().map(u64::to_string).collect();
            match ask("POST", format!("/plan/{g}/committed"), ids.join(" ")) {
                Ok(Some((200, _))) => {}
                Ok(Some((code, text))) => {
                    sent = Err(format!("the live view answered {code}: {text}"))
                }
                Ok(None) => {}
                Err(e) => sent = Err(e),
            }
            match sent {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => fail(format!("written, but the live view was not told: {e}")),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tfmd::{parser::Document, Others};

    fn add(plan: &mut Plan, title: &str, after: &[&str]) -> String {
        plan.step(Event::Add {
            title: title.into(),
            tags: vec!["live".into()],
            after: after.iter().map(|s| s.to_string()).collect(),
            desc: "line one\nline two".into(),
        })
        .unwrap()
    }

    #[test]
    fn a_proposal_is_declined_edited_and_restored_in_place() {
        let mut p = Plan::default();
        assert_eq!(add(&mut p, "first", &[]), "p1");
        assert_eq!(add(&mut p, "second", &["p1"]), "p2");
        assert_eq!(p.step(Event::Ask("which?".into())), Ok("q1".into()));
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
    fn the_plan_goes_over_the_wire_and_back() {
        let mut p = Plan::default();
        add(&mut p, "tab\there", &["12"]);
        p.step(Event::Ask("a\nb".into())).unwrap();
        p.step(Event::Answer("q1".into(), "yes\\no".into()))
            .unwrap();
        p.step(Event::Decline("p1".into())).unwrap();
        let q = Plan::decode(&p.encode());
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
        p.step(Event::Ask("which db?".into())).unwrap();
        p.step(Event::Ask("never answered".into())).unwrap();
        p.step(Event::Answer("q1".into(), "sqlite".into())).unwrap();
        let (msg, ids) = write(&mut doc, &Others::default(), &p, 10, 100).unwrap();
        assert_eq!(ids, [100, 101]);
        assert!(msg.starts_with("created 2"), "{msg}");
        let text = doc.render();
        assert!(
            text.contains("## [todo] one\n`100` `live`\\\n`<10`\n\nline one line two"),
            "{text}"
        );
        assert!(
            text.contains("## [todo] two\n`101` `live`\\\n`<100`"),
            "{text}"
        );
        assert!(!text.contains("dropped") && !text.contains("never answered"));
        let goal = &doc.tasks[doc.tasks.iter().position(|t| t.id == Some(10)).unwrap()];
        assert_eq!(goal.notes(), [('C', "Q: which db?\nA: sqlite".to_string())]);
        assert!(doc.diagnostics.is_empty());
    }

    #[test]
    fn answers_of_a_goal_that_is_not_written_go_to_the_first_new_task() {
        let mut doc = Document::parse("## [todo] other\n`1`\n");
        let mut p = Plan::default();
        add(&mut p, "new", &[]);
        p.step(Event::Ask("q".into())).unwrap();
        p.step(Event::Answer("q1".into(), "a".into())).unwrap();
        let (_, ids) = write(&mut doc, &Others::default(), &p, 99, 200).unwrap();
        let t = doc.tasks.iter().find(|t| t.id == Some(ids[0])).unwrap();
        assert_eq!(t.notes().len(), 1);
    }

    #[test]
    fn the_arguments_become_commands() {
        let no = || Ok(String::new());
        let c = |v: &[&str]| parse(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>(), no);
        let Cmd::Send(m, path, body) =
            c(&["add", "5", "a title", "-t", "live", "--after", "p1"]).unwrap()
        else {
            panic!()
        };
        assert_eq!((m, path.as_str()), ("POST", "/plan/5/add"));
        assert_eq!(body, "title: a title\ntag: live\nafter: p1\n\n");
        assert_eq!(c(&["commit", "5"]).unwrap(), Cmd::Commit(5));
        assert_eq!(c(&["changes", "0"]).unwrap(), Cmd::Changes(0));
        for bad in [
            &["add"][..],
            &["add", "x", "t"],
            &["add", "5", "a", "b"],
            &["ask", "5"],
            &["go"],
            &[],
        ] {
            assert!(c(bad).is_err(), "{bad:?}");
        }
    }
}
