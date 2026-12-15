//! `tf new` and the state commands `tf todo|backlog|done|rip`: the deterministic edits of `tf.md`.

use crate::tfmd::graph::{Dir, Graph};
use crate::tfmd::parser::{Document, Pic, Task};
use crate::tfmd::{self};
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

const WIDTH: usize = 100;

fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Wraps paragraphs (split by blank lines) at `WIDTH` columns.
fn wrap(text: &str) -> Vec<String> {
    let mut out = vec![];
    for para in text.split("\n\n") {
        let mut line = String::new();
        for w in para.split_whitespace() {
            if !line.is_empty() && line.chars().count() + 1 + w.chars().count() > WIDTH {
                out.push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(w);
        }
        if !line.is_empty() {
            out.push(line);
        }
        out.push(String::new());
    }
    out.pop();
    out
}

fn check_tag(tag: &str) -> Result<(), String> {
    let bad = tag.is_empty()
        || tag.chars().all(|c| c.is_ascii_digit())
        || tag.starts_with(['#', '<', '>', '/'])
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
        doc.tasks.iter().position(|t| g(t) >= group).unwrap_or(doc.tasks.len())
    } else {
        doc.tasks.iter().rposition(|t| g(t) <= group).map_or(0, |i| i + 1)
    }
}

/// Adds a new open task after the last open one; returns its id.
pub fn new_task(doc: &mut Document, title: &str, tags: &[String], desc: &str, now: u64) -> Result<u64, String> {
    let title = title.trim();
    if title.is_empty() || title.contains('\n') {
        return Err("the title is one non-empty line".into());
    }
    tags.iter().try_for_each(|t| check_tag(t))?;
    let mut id = now;
    while doc.find(id).is_some() {
        id += 1;
    }
    let mut chips = vec![format!("`{id}`")];
    chips.extend(tags.iter().map(|t| format!("`{t}`")));
    let mut text = format!("## {} {title}\n{}", Pic::Todo.glyph(), chips.join(" "));
    if !desc.trim().is_empty() {
        text.push_str("\n\n");
        text.push_str(&wrap(desc).join("\n"));
    }
    let mut diags = vec![];
    let task = Task::parse(0, text.lines().map(str::to_string).collect(), &mut diags);
    let at = insert_at(doc, 0, false);
    doc.tasks.insert(at, task);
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

fn set_heading(task: &mut Task, pic: Pic) {
    let title = task.title.trim_start_matches("~~").trim_end_matches("~~").to_string();
    let title = if pic == Pic::Rip { format!("~~{title}~~") } else { title };
    task.title = title.clone();
    task.pic = Some(pic);
    task.lines[0] = format!("## {} {title}", pic.glyph());
}

/// Moves the tasks `ids` to `state`, in the order given. Changes `doc` only when all succeed.
pub fn set_state(doc: &mut Document, ids: &[u64], state: State) -> Result<(), String> {
    let mut work = doc.clone();
    for &id in ids {
        let i = work.find(id).ok_or_else(|| format!("no task with id {id}"))?;
        let cur = work.tasks[i].pic.ok_or_else(|| format!("task {id} has no valid pic"))?;
        if cur == Pic::Job {
            return Err(format!("task {id} is a job: a job never changes its pic"));
        }
        let want = state.pic();
        if state == State::Done {
            let g = Graph::new(&work);
            if let Some(b) = g.next(id, Dir::BlockedBy).iter().find(|&&b| g.pic(b).is_some_and(Pic::is_open)) {
                return Err(format!("task {id} is blocked by the open task {b}"));
            }
        }
        // `todo` keeps a question a question.
        let want = if state == State::Todo && cur == Pic::Question { cur } else { want };
        let mut task = work.tasks.remove(i);
        set_heading(&mut task, want);
        let at = insert_at(&work, want.group(), matches!(state, State::Done | State::Rip));
        work.tasks.insert(at, task);
    }
    *doc = work;
    Ok(())
}

fn fail(msg: &str) -> ExitCode {
    eprintln!("{msg}");
    ExitCode::FAILURE
}

/// Loads `tf.md`, runs `edit`, and saves it. A file with parse problems is never written.
fn edit_file(cmd: &str, edit: impl FnOnce(&mut Document) -> Result<String, String>) -> ExitCode {
    let (path, mut doc) = match tfmd::load(cmd) {
        Ok(x) => x,
        Err(e) => return fail(&e),
    };
    if !doc.diagnostics.is_empty() {
        for d in &doc.diagnostics {
            eprintln!("{}:{}: {}", path.display(), d.line, d.message);
        }
        return fail(&format!("tf {cmd}: {} has problems; nothing written", path.display()));
    }
    match edit(&mut doc) {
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

pub fn run_new(args: &[String]) -> ExitCode {
    const USAGE: &str = "usage: tf new <title> [-t <tag>...] [-d <description>]";
    let (mut title, mut tags, mut desc) = (vec![], vec![], vec![]);
    let mut cur = 0; // 0 title, 1 tags, 2 description
    for a in args {
        match a.as_str() {
            "-t" => cur = 1,
            "-d" => cur = 2,
            s => [&mut title, &mut tags, &mut desc][cur].push(s.to_string()),
        }
    }
    if title.is_empty() {
        return fail(USAGE);
    }
    edit_file("new", |doc| {
        let id = new_task(doc, &title.join(" "), &tags, &desc.join(" "), unix_now())?;
        Ok(format!("created {id}"))
    })
}

pub fn run_state(cmd: &str, state: State, args: &[String]) -> ExitCode {
    let ids: Result<Vec<u64>, _> = args.iter().map(|a| a.parse::<u64>()).collect();
    let ids = match ids {
        Ok(v) if !v.is_empty() => v,
        _ => return fail(&format!("usage: tf {cmd} <task_id>...")),
    };
    edit_file(cmd, |doc| {
        set_state(doc, &ids, state)?;
        Ok(format!("{cmd}: {}", args.join(" ")))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOC: &str = "## ⬜ a\n`1`\n\n## ❔ q\n`2`\n\n## 💤 b\n`3`\n\n## ✅ old\n`4`\n\n## 🔁 j\n`5`\n";

    fn order(d: &Document) -> Vec<u64> {
        d.tasks.iter().filter_map(|t| t.id).collect()
    }

    #[test]
    fn new_goes_after_the_last_open() {
        let mut d = Document::parse(DOC);
        let id = new_task(&mut d, "fresh one", &["cli".into()], "some words", 100).unwrap();
        assert_eq!(order(&d), [1, 2, id, 3, 4, 5]);
        assert_eq!(d.tasks[2].lines, ["## ⬜ fresh one", "`100` `cli`", "", "some words"]);
        assert!(new_task(&mut d, "x", &["123".into()], "", 100).is_err());
        assert_eq!(new_task(&mut d, "y", &[], "", 100).unwrap(), 101);
    }

    #[test]
    fn done_goes_to_the_top_of_closed_and_rip_strikes() {
        let mut d = Document::parse(DOC);
        set_state(&mut d, &[1], State::Done).unwrap();
        assert_eq!(order(&d), [2, 3, 1, 4, 5]);
        set_state(&mut d, &[3], State::Rip).unwrap();
        assert_eq!(order(&d), [2, 3, 1, 4, 5]);
        assert_eq!(d.tasks[1].lines[0], "## 🪦 ~~b~~");
        set_state(&mut d, &[3], State::Backlog).unwrap();
        assert_eq!(d.tasks[0].lines[0], "## ❔ q");
        assert_eq!(order(&d), [2, 3, 1, 4, 5]);
        assert_eq!(d.tasks[1].lines[0], "## 💤 b");
    }

    #[test]
    fn done_refuses_while_blocked_and_is_atomic() {
        let mut d = Document::parse("## ⬜ a\n`1`\\\n`<2`\n\n## ⬜ b\n`2`\n");
        let before = d.render();
        assert!(set_state(&mut d, &[1], State::Done).unwrap_err().contains("blocked by the open task 2"));
        assert!(set_state(&mut d, &[2, 9], State::Done).is_err());
        assert_eq!(d.render(), before);
        set_state(&mut d, &[2, 1], State::Done).unwrap();
        assert_eq!(order(&d), [1, 2]);
    }

    #[test]
    fn jobs_never_change() {
        let mut d = Document::parse(DOC);
        assert!(set_state(&mut d, &[5], State::Done).is_err());
    }

    #[test]
    fn wraps_at_the_width() {
        let text = "word ".repeat(60);
        assert!(wrap(&text).iter().all(|l| l.chars().count() <= WIDTH));
    }
}
