//! What waits for the owner, and what of it is news: the page makes browser notifications of it.
//!
//! The page asks after every graph, in a hidden tab too, where nothing is drawn: so nothing here is a part
//! of `App`.

use crate::model::{Awaits, GroomState, Input, Mode, Next, Session};
use serde::Serialize;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

/// The `session` of what waits in no session: the login.
const NO_SESSION: u64 = 0;

/// A session that waits for the owner, whatever for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Wait {
    pub session: u64,
    pub title: String,
    pub body: String,
    /// What exactly waits: one that was not there before is news.
    #[serde(skip)]
    keys: BTreeSet<String>,
}

/// What changed since the last graph.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Notices {
    pub show: Vec<Wait>,
    /// The sessions that wait no more.
    pub over: Vec<u64>,
}

/// Everything that waits for the owner, one for each session.
pub fn waits(input: &Input) -> Vec<Wait> {
    let mut out: Vec<Wait> = Vec::new();
    for s in input.all_sessions() {
        let all = of_session(input, s);
        if all.is_empty() {
            continue;
        }
        let texts: Vec<&str> = all.iter().map(|(_, text)| text.as_str()).collect();
        let goal = input.nodes.iter().find(|t| t.id == s.goal());
        let title = match (s.title.as_str(), goal) {
            ("", Some(t)) => t.title.clone(),
            ("", None) => format!("session {}", s.goal()),
            (title, _) => title.to_string(),
        };
        out.push(Wait {
            session: s.id,
            title,
            body: format!("{}\n{}", texts.join("\n"), s.root)
                .trim_end()
                .to_string(),
            keys: all.iter().flat_map(|(keys, _)| keys.clone()).collect(),
        });
    }
    if input.account.state == "out" && input.account.doing.is_empty() {
        out.push(Wait {
            session: NO_SESSION,
            title: "claude is not logged in".into(),
            body: "log in, for the agents cannot work".into(),
            keys: BTreeSet::from(["login".into()]),
        });
    }
    out
}

/// What waits in the session `s`: the keys of each kind and its line of text.
fn of_session(input: &Input, s: &Session) -> Vec<(Vec<String>, String)> {
    let mut out = Vec::new();
    let one = |key: &str, text: &str| (vec![key.to_string()], text.to_string());
    // the questions of a grooming are a part of its result
    let plans = input.plans.iter().filter(|p| p.goal == s.id);
    let asked: Vec<_> = plans
        .flat_map(|p| &p.questions)
        .filter(|q| q.awaits != Awaits::No && s.groomings.is_empty())
        .collect();
    if let Some(first) = asked.first() {
        let there = match asked.iter().any(|q| q.awaits == Awaits::Terminal) {
            true => " in the terminal",
            false => "",
        };
        let text = match asked.len() {
            1 => format!("a question to answer{there}: {}", first.text),
            n => format!("{n} questions to answer{there}"),
        };
        // where it is asked is not in the key: one that moves to the terminal is no news
        let keys = asked.iter().map(|q| format!("ask {} {}", q.key, q.text));
        out.push((keys.collect(), text));
    }
    match s.next {
        // what a failed session offers next is a way out of the failure
        _ if s.left.is_some() => out.push(one(
            "failed",
            "the agent failed: continue, restart or end it",
        )),
        Some(Next::Groom) => {
            let of = |state| s.groomings.iter().filter(move |g| g.state == state);
            let keys = |state| of(state).map(|g| format!("groom {} {}", g.id, g.n));
            let ready = keys(GroomState::Ready).collect::<Vec<_>>();
            if !ready.is_empty() {
                out.push((ready, "a grooming to accept".into()));
            }
            let failed: Vec<_> = keys(GroomState::Failed)
                .map(|k| format!("{k} failed"))
                .collect();
            if !failed.is_empty() {
                out.push((failed, "a grooming failed".into()));
            }
        }
        Some(Next::Plan) => out.push(one("plan", "its open tasks wait for the plan")),
        Some(Next::Approve) => out.push(one("approve", "a plan to approve")),
        // one in the queue starts by itself
        Some(Next::Start) if s.queued.is_some() => {}
        Some(Next::Start) => out.push(one("start", "a saved plan to start")),
        // it is one of the questions
        Some(Next::Finalize) => {}
        None if s.mode == Some(Mode::Ready) => {
            out.push(one("approve", "a plan to approve in the terminal"))
        }
        None => {}
    }
    for (what, why) in [
        ("it did not start", &s.refused),
        ("your message has no answer", &s.unanswered),
    ] {
        if !why.is_empty() {
            let text = format!("{what}: {why}");
            out.push(one(&text, &text));
        }
    }
    out
}

/// What waited in the last graph; None before the first one.
#[derive(Default)]
pub struct Seen(Option<BTreeMap<u64, BTreeSet<String>>>);

impl Seen {
    /// The news of `waits`. What is there while the owner looks (`focused`), or when the page loads, is known
    /// from then on and never news.
    pub fn next(&mut self, waits: Vec<Wait>, focused: bool) -> Notices {
        let now = waits.iter().map(|w| (w.session, w.keys.clone())).collect();
        let Some(old) = self.0.replace(now) else {
            return Notices::default();
        };
        let there: BTreeSet<u64> = waits.iter().map(|w| w.session).collect();
        let news = |w: &Wait| {
            let old = old.get(&w.session);
            !focused && old.is_none_or(|old| !w.keys.is_subset(old))
        };
        let show = waits.into_iter().filter(news).collect();
        let over = old.into_keys().filter(|id| !there.contains(id)).collect();
        Notices { show, over }
    }
}

thread_local! {
    static WAITS: RefCell<Option<Vec<Wait>>> = const { RefCell::new(None) };
    static SEEN: RefCell<Seen> = const { RefCell::new(Seen(None)) };
}

/// The page got a graph.
pub fn set(input: &Input) {
    let all = waits(input);
    WAITS.with(|w| *w.borrow_mut() = Some(all));
}

/// The news of that graph; nothing when none came since the last call.
pub fn take(focused: bool) -> Notices {
    let waits = WAITS.with(|w| w.borrow_mut().take());
    let news = |w| SEEN.with(|s| s.borrow_mut().next(w, focused));
    waits.map(news).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(session: &str, rest: &str) -> Input {
        let json = format!(
            r#"{{"nodes":[{{"id":5,"title":"five","state":"todo"}}],
            "sessions":[{{"id":5,"root":"dev/a","tasks":[{{"id":5}}]{session}}}]{rest}}}"#
        );
        serde_json::from_str(&json).unwrap()
    }

    fn asks(all: &[(&str, &str)]) -> Input {
        let q = |(key, awaits): &(&str, &str)| {
            format!(r#"{{"key":"{key}","text":"which {key}?","awaits":"{awaits}"}}"#)
        };
        let all: Vec<String> = all.iter().map(q).collect();
        input(
            "",
            &format!(r#","plans":[{{"goal":5,"questions":[{}]}}]"#, all.join(",")),
        )
    }

    fn body(input: &Input) -> String {
        let all = waits(input);
        assert!(all.len() < 2, "{all:?}");
        all.first().map_or(String::new(), |w| w.body.clone())
    }

    #[test]
    fn everything_that_waits_for_the_owner_is_one_notice_of_its_session() {
        let of = |session: &str| body(&input(session, ""));
        assert_eq!(of(""), "");
        assert_eq!(
            of(r#","next":"approve","mode":"plan ready""#),
            "a plan to approve
dev/a"
        );
        assert_eq!(
            of(r#","mode":"plan ready""#),
            "a plan to approve in the terminal
dev/a"
        );
        assert_eq!(of(r#","mode":"planning""#), "");
        assert!(of(r#","next":"plan""#).contains("wait for the plan"));
        assert!(of(r#","next":"start","saved":{}"#).contains("to start"));
        assert_eq!(
            of(r#","next":"start","saved":{},"queued":{"at":1,"of":1}"#),
            ""
        );
        // a failed one offers a next step too, and says only that it failed
        let failed = of(r#","ended":9,"next":"plan","left":[]"#);
        assert_eq!(
            failed,
            "the agent failed: continue, restart or end it
dev/a"
        );
        assert!(of(r#","refused":"no room""#).contains("it did not start: no room"));
        assert!(of(r#","ended":9,"unanswered":"it was lost""#).contains("it was lost"));
        let groom = |state: &str| {
            let g = format!(r#","next":"groom","groomings":[{{"id":5,"state":"{state}","n":1}}]"#);
            of(&g)
        };
        assert!(groom("ready").contains("to accept"));
        assert!(groom("failed").contains("a grooming failed"));
        // with no title of its own it has the one of its goal
        let title = |s: &str| waits(&input(s, ""))[0].title.clone();
        assert_eq!(title(r#","next":"plan""#), "five");
        assert_eq!(title(r#","next":"plan","title":"the work""#), "the work");
    }

    #[test]
    fn an_open_question_waits_wherever_it_is_asked() {
        assert_eq!(
            body(&asks(&[("q1", "page")])),
            "a question to answer: which q1?
dev/a"
        );
        assert!(body(&asks(&[("q1", "terminal")])).contains("in the terminal: which q1?"));
        let two = asks(&[("q1", "page"), ("q2", "page"), ("q3", "")]);
        assert_eq!(body(&two), "2 questions to answer\ndev/a");
        assert_eq!(body(&asks(&[("q1", "")])), "");
    }

    #[test]
    fn a_logout_waits_with_no_session() {
        let of = |account: &str| waits(&input("", &format!(r#","account":{{{account}}}"#)));
        let out = of(r#""state":"out""#);
        assert_eq!((out.len(), out[0].session), (1, NO_SESSION));
        assert!(of(r#""state":"out","doing":"login""#).is_empty());
        assert!(of(r#""state":"in""#).is_empty() && of("").is_empty());
    }

    #[test]
    fn only_what_was_not_there_is_news() {
        let mut seen = Seen::default();
        let mut next = |all: &[(&str, &str)], focused| {
            let n = seen.next(waits(&asks(all)), focused);
            (n.show.len(), n.over)
        };
        // the first graph after a load is no news
        assert_eq!(next(&[("q1", "page")], false), (0, vec![]));
        assert_eq!(next(&[("q1", "page")], false), (0, vec![]));
        assert_eq!(next(&[("q1", "")], false), (0, vec![5]));
        assert_eq!(next(&[("q2", "page")], false), (1, vec![]));
        assert_eq!(next(&[("q2", "page")], false), (0, vec![]));
        // it moves to the terminal, and another one comes
        assert_eq!(next(&[("q2", "terminal")], false), (0, vec![]));
        assert_eq!(next(&[("q2", "page"), ("q3", "page")], false), (1, vec![]));
        // one of two is answered
        assert_eq!(next(&[("q3", "page")], false), (0, vec![]));
        // what the owner saw is no news once they leave
        assert_eq!(next(&[("q4", "page")], true), (0, vec![]));
        assert_eq!(next(&[("q4", "page")], false), (0, vec![]));
        assert_eq!(next(&[], true), (0, vec![5]));
    }
}
