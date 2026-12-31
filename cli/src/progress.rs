//! How far a session and its tasks are, by rule: the four stages of the life of a task (`Stage`), when a
//! session was in each (`Stay`), and the steps of its approved plan (`Step`). The server keeps them with
//! the session (`ui`, `store`); here is what follows from them, with no clock and no state.

/// A stage of the life of a task, in its order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    Groom,
    Plan,
    Implement,
    /// The agent does what the owner chose as the end of the session.
    Finalize,
}

impl Stage {
    pub const ALL: [Stage; 4] = [Stage::Groom, Stage::Plan, Stage::Implement, Stage::Finalize];

    pub fn name(self) -> &'static str {
        match self {
            Stage::Groom => "groom",
            Stage::Plan => "plan",
            Stage::Implement => "implement",
            Stage::Finalize => "finalize",
        }
    }

    pub fn named(name: &str) -> Option<Stage> {
        Stage::ALL.into_iter().find(|s| s.name() == name)
    }

    /// The stage the next step of the owner belongs to (`State::next_of`).
    pub fn of_next(next: &str) -> Option<Stage> {
        match next {
            "groom" => Some(Stage::Groom),
            "plan" | "approve" => Some(Stage::Plan),
            "start" => Some(Stage::Implement),
            "finalize" => Some(Stage::Finalize),
            _ => None,
        }
    }
}

/// How far a stage is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Done,
    Now,
    /// It is the turn of the owner.
    Waits,
    Todo,
    /// The work went on without it.
    Skipped,
    Failed,
}

impl Look {
    pub fn name(self) -> &'static str {
        match self {
            Look::Done => "done",
            Look::Now => "now",
            Look::Waits => "waits",
            Look::Todo => "todo",
            Look::Skipped => "skipped",
            Look::Failed => "failed",
        }
    }
}

/// The task of the row of the session itself.
pub const ALL: u64 = 0;

/// A session was in a stage with a task, or by itself (`ALL`): one row for each, however often.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stay {
    pub stage: Stage,
    pub task: u64,
    /// The unix times it began, the last time, and ended; None while it goes on.
    pub at: u64,
    pub end: Option<u64>,
    /// It was finished, now or an earlier time.
    pub done: bool,
    /// The time the service calls of it took; the time of an agent is in its usage.
    pub secs: u64,
}

/// The row of the stage and the task.
pub fn row(rows: &[Stay], stage: Stage, task: u64) -> Option<&Stay> {
    rows.iter().find(|r| r.stage == stage && r.task == task)
}

/// The stage goes on with the task: its row, which begins `now` unless it is open.
pub fn enter(rows: &mut Vec<Stay>, stage: Stage, task: u64, now: u64) -> &mut Stay {
    let at = match rows.iter().position(|r| r.stage == stage && r.task == task) {
        Some(at) => at,
        None => {
            rows.push(Stay {
                stage,
                task,
                at: now,
                end: None,
                done: false,
                secs: 0,
            });
            rows.len() - 1
        }
    };
    let r = &mut rows[at];
    if r.end.take().is_some() {
        r.at = now;
    }
    r
}

/// Ends the open rows that `on` does not have; `done` says which of them are finished.
pub fn leave(rows: &mut [Stay], on: &[(Stage, u64)], now: u64, done: impl Fn(Stage, u64) -> bool) {
    let open = rows.iter_mut().filter(|r| r.end.is_none());
    for r in open.filter(|r| !on.contains(&(r.stage, r.task))) {
        r.end = Some(now);
        r.done |= done(r.stage, r.task);
    }
}

/// How far each stage of a session is. `now` is the one it is in, `next` the one the next step of the
/// owner belongs to, `asks` that a question of it waits, `failed` the one that went wrong, and `over`
/// that nothing goes on by itself.
pub fn looks(
    rows: &[Stay],
    now: Option<Stage>,
    next: Option<Stage>,
    asks: bool,
    failed: Option<Stage>,
    over: bool,
) -> [Look; 4] {
    let done = |s: Stage| row(rows, s, ALL).is_some_and(|r| r.done);
    let later = |s: Stage| Stage::ALL.into_iter().any(|x| x > s && done(x));
    Stage::ALL.map(|s| match next.or(now) {
        _ if failed == Some(s) => Look::Failed,
        Some(at) if s == at => match next.is_some() || asks {
            true => Look::Waits,
            false => Look::Now,
        },
        Some(at) if s > at => Look::Todo,
        _ if done(s) => Look::Done,
        Some(_) => Look::Skipped,
        None if over || later(s) => Look::Skipped,
        None => Look::Todo,
    })
}

/// How far a step of a plan is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum StepState {
    #[default]
    Todo,
    Now,
    Done,
}

impl StepState {
    pub fn name(self) -> &'static str {
        match self {
            StepState::Todo => "todo",
            StepState::Now => "now",
            StepState::Done => "done",
        }
    }

    pub fn named(name: &str) -> StepState {
        match name {
            "now" => StepState::Now,
            "done" => StepState::Done,
            _ => StepState::Todo,
        }
    }
}

/// A step of the approved plan.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Step {
    pub text: String,
    /// The tasks it belongs to.
    pub tasks: Vec<u64>,
    pub state: StepState,
}

/// The lines under the heading `## <name>` of a plan, without its code blocks; None when it has no such heading.
fn section<'a>(plan: &'a str, name: &str) -> Option<Vec<&'a str>> {
    let mut all = None;
    let (mut here, mut fence) = (false, false);
    for line in plan.lines() {
        if line.trim_start().starts_with("```") {
            fence = !fence;
            continue;
        }
        if fence {
            continue;
        }
        if line.starts_with('#') {
            let head = line.strip_prefix("## ");
            here = head.is_some_and(|h| h.trim().eq_ignore_ascii_case(name));
            if here {
                all.get_or_insert_with(Vec::new);
            }
        } else if here {
            all.get_or_insert_with(Vec::new).push(line);
        }
    }
    all
}

/// Whether the plan may wait in the queue of its project, or why not. Its section `## End` says it in one line,
/// `Queue: yes` or `Queue: no, <reason>`: yes promises that the end leaves the work in the default branch, that
/// branch checked out and nothing uncommitted, for the plan after it starts there.
pub fn queueable(plan: &str) -> Result<(), String> {
    let end = section(plan, "end").ok_or("the plan has no section `## End`")?;
    let says = end.iter().filter_map(|l| l.trim().strip_prefix("Queue:"));
    let says: Vec<&str> = says.map(str::trim).collect();
    match says[..] {
        [] => Err("`## End` has no line `Queue: yes` or `Queue: no, <reason>`".into()),
        ["yes"] => Ok(()),
        [no] => match no
            .strip_prefix("no")
            .map(|why| why.trim_matches([',', ' ']))
        {
            Some("") => Err("its end does not merge".into()),
            Some(why) if no.starts_with("no,") => Err(why.into()),
            _ => Err(format!("`Queue: {no}` is neither `yes` nor `no, <reason>`")),
        },
        _ => Err("`## End` has more than one line `Queue:`".into()),
    }
}

/// The steps of a plan: the numbered list under its heading `## Steps`, `1. <text> (<task>)`. `keys` says
/// which task a proposal (`p1`) became. Nothing when the plan has no such list.
pub fn steps(plan: &str, keys: &[(String, u64)]) -> Vec<Step> {
    let mut all: Vec<String> = Vec::new();
    for line in section(plan, "steps").unwrap_or_default() {
        let digits = line.trim_start_matches(|c: char| c.is_ascii_digit());
        let item = digits
            .strip_prefix(". ")
            .or_else(|| digits.strip_prefix(") "));
        match item.filter(|_| digits.len() < line.len()) {
            Some(text) => all.push(text.trim().into()),
            // a long item goes on in an indented line
            None if line.starts_with(' ') && !line.trim().is_empty() => {
                if let Some(last) = all.last_mut() {
                    last.push(' ');
                    last.push_str(line.trim());
                }
            }
            None => {}
        }
    }
    all.iter().map(|text| step_of(text, keys)).collect()
}

/// The step an item says: the brackets at its end name its tasks, by the id or by the key.
fn step_of(text: &str, keys: &[(String, u64)]) -> Step {
    let clean = |t: &str| t.trim().replace('`', "");
    let named = text.strip_suffix(')').and_then(|t| t.rsplit_once('('));
    let tasks = named.and_then(|(_, refs)| {
        let words = refs.split([',', ' ']).filter(|w| !w.is_empty());
        let of = |w: &str| {
            let w = w.trim_matches('`');
            let key = keys.iter().find(|(k, _)| k == w).map(|k| k.1);
            // the key of a proposal that is not written yet is a name too, of no task
            let bare = w
                .strip_prefix('p')
                .is_some_and(|n| n.parse::<u64>().is_ok());
            match w.parse::<u64>() {
                Ok(id) => Some(Some(id)),
                Err(_) if key.is_some() || bare => Some(key),
                Err(_) => None,
            }
        };
        let all: Option<Vec<Option<u64>>> = words.map(of).collect();
        all.filter(|a| !a.is_empty())
    });
    match (named, tasks) {
        (Some((text, _)), Some(tasks)) => Step {
            text: clean(text),
            tasks: tasks.into_iter().flatten().collect(),
            state: StepState::Todo,
        },
        _ => Step {
            text: clean(text),
            ..Step::default()
        },
    }
}

/// The step `n` (the first is 1) is worked now: the ones before it are done, the ones after it wait,
/// but for those whose tasks are `closed`. False when there is no such step.
pub fn go(steps: &mut [Step], n: usize, closed: impl Fn(u64) -> bool) -> bool {
    if n == 0 || n > steps.len() {
        return false;
    }
    for (i, s) in steps.iter_mut().enumerate() {
        s.state = match i + 1 {
            i if i < n => StepState::Done,
            i if i == n => StepState::Now,
            _ if !s.tasks.is_empty() && s.tasks.iter().all(|t| closed(*t)) => StepState::Done,
            _ => StepState::Todo,
        };
    }
    true
}

/// A task was closed: the steps that have only closed tasks are done.
pub fn finish(steps: &mut [Step], closed: impl Fn(u64) -> bool) {
    let over = |s: &&mut Step| !s.tasks.is_empty() && s.tasks.iter().all(|t| closed(*t));
    steps
        .iter_mut()
        .filter(over)
        .for_each(|s| s.state = StepState::Done);
}

#[cfg(test)]
mod tests {
    use super::*;
    use Look::*;
    use Stage::*;

    fn stay(stage: Stage, end: Option<u64>, done: bool) -> Stay {
        Stay {
            stage,
            task: ALL,
            at: 1,
            end,
            done,
            secs: 0,
        }
    }

    #[test]
    fn the_stages_of_a_session_are_drawn_by_rule() {
        let l =
            |rows: &[Stay], now, next, asks, failed| looks(rows, now, next, asks, failed, false);
        assert_eq!(
            l(&[], Some(Groom), None, false, None),
            [Now, Todo, Todo, Todo]
        );
        assert_eq!(
            l(&[], Some(Groom), Some(Groom), false, None),
            [Waits, Todo, Todo, Todo]
        );
        // a plan with no grooming before it
        assert_eq!(
            l(&[], Some(Plan), None, true, None),
            [Skipped, Waits, Todo, Todo]
        );
        let rows = [
            stay(Groom, Some(2), true),
            stay(Plan, Some(3), true),
            stay(Implement, Some(4), false),
        ];
        assert_eq!(
            l(&rows, Some(Implement), None, false, None),
            [Done, Done, Now, Todo]
        );
        assert_eq!(
            l(&rows, None, Some(Plan), false, Some(Implement)),
            [Done, Waits, Failed, Todo]
        );
        // the end: what never was is skipped
        let rows = [stay(Plan, Some(3), true), stay(Implement, Some(4), true)];
        assert_eq!(
            looks(&rows, None, None, false, None, true),
            [Skipped, Done, Done, Skipped]
        );
        assert_eq!(l(&rows, None, None, false, None)[3], Todo);
    }

    #[test]
    fn a_stay_begins_once_and_ends_when_the_session_goes_on() {
        let mut rows = Vec::new();
        enter(&mut rows, Plan, 5, 10);
        enter(&mut rows, Plan, 5, 11);
        assert_eq!((rows.len(), rows[0].at, rows[0].end), (1, 10, None));
        leave(&mut rows, &[(Plan, 5)], 12, |_, _| true);
        assert_eq!(rows[0].end, None);
        leave(&mut rows, &[], 13, |_, _| true);
        assert_eq!((rows[0].end, rows[0].done), (Some(13), true));
        // again: it was finished once, whatever comes of this time
        enter(&mut rows, Plan, 5, 20);
        leave(&mut rows, &[], 21, |_, _| false);
        assert_eq!((rows[0].at, rows[0].done), (20, true));
    }

    #[test]
    fn the_steps_are_the_numbered_list_of_the_plan() {
        let plan = "# Plan\n\n1. not a step\n\n## Steps\n\n1. the `store` (p1)\n2. a long one\n   that goes on (7, p2)\n3. no task (see the notes)\n\n## Tasks written from this plan\n\n1. no\n";
        let of = |keys: &[(String, u64)]| -> Vec<(String, Vec<u64>)> {
            let all = steps(plan, keys).into_iter();
            all.map(|s| (s.text, s.tasks)).collect()
        };
        let keys = [("p1".to_string(), 5), ("p2".to_string(), 6)];
        assert_eq!(
            of(&keys),
            [
                ("the store".to_string(), vec![5]),
                ("a long one that goes on".to_string(), vec![7, 6]),
                ("no task (see the notes)".to_string(), vec![]),
            ]
        );
        assert_eq!(of(&[])[0], ("the store".to_string(), vec![]));
        assert_eq!(steps("no list\n\n1. here", &[]), []);
    }

    #[test]
    fn a_plan_says_in_its_end_whether_it_may_be_queued() {
        let end =
            |lines: &str| queueable(&format!("# P\n\n## End\n\n{lines}\n\n## Steps\n\n1. a\n"));
        assert_eq!(end("merge into main\n\nQueue: yes"), Ok(()));
        for (lines, why) in [
            ("Queue: no, it only commits", "it only commits"),
            ("Queue: no", "its end does not merge"),
            ("Queue: maybe", "neither `yes`"),
            ("Queue: nothing", "neither `yes`"),
            ("merge into main", "has no line"),
            ("```\nQueue: yes\n```", "has no line"),
            ("Queue: yes\nQueue: no, x", "more than one"),
        ] {
            let said = end(lines).unwrap_err();
            assert!(said.contains(why), "{lines}: {said}");
        }
        assert!(queueable("Queue: yes\n").unwrap_err().contains("## End"));
        // the line counts in that section only
        assert!(queueable("## End\n\n## Steps\nQueue: yes\n").is_err());
    }

    #[test]
    fn a_step_that_is_worked_finishes_the_ones_before_it() {
        let mut all = steps("## Steps\n1. a (5)\n2. b (5)\n3. c (6)\n4. d (7)\n", &[]);
        let states = |all: &[Step]| all.iter().map(|s| s.state.name()).collect::<Vec<_>>();
        assert!(go(&mut all, 2, |_| false));
        assert_eq!(states(&all), ["done", "now", "todo", "todo"]);
        assert!(!go(&mut all, 5, |_| false) && !go(&mut all, 0, |_| false));
        finish(&mut all, |t| t == 5 || t == 7);
        assert_eq!(states(&all), ["done", "done", "todo", "done"]);
        assert!(go(&mut all, 3, |t| t == 7));
        assert_eq!(states(&all), ["done", "done", "now", "done"]);
    }
}
