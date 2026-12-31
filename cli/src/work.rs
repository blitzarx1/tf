//! `tf work`: what was done for a finished task, from the commits and the session its header names. An
//! agent that builds on the task reads the files it changed in a few lines, in place of a search
//! for them in the code; the diff and the approved plan only when it asks for them. It never
//! prints a conversation: that costs more than it saves. What is missing is said, nothing else is
//! put in its place.

use crate::index;
use crate::tfmd::{self, parser::Task};
use crate::transcript::{Entry, Kind, Reader};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

pub const USAGE: &str = "usage: tf work <task_id> [--diff [<path>...] | --plan]
  What was done for a finished task, from the chips of its header: for each commit its hash, its
  subject and the files it changed. It only reads.
  --diff [<path>...]  the changes of the commits too, of these files only when some are named (as the
                      list of the files names them)
  --plan              the plan the owner approved for it: the last one approved in the session of the task
                      before its first commit; with no commit the last one that names the task
  A diff shows the code of its day: read the file as it is now before you change it. `tf done <id>
  --commit <ref>` is what writes the commits of a task.";

#[derive(Debug, PartialEq, Eq)]
enum What {
    Files,
    Diff(Vec<String>),
    Plan,
}

fn parse(args: &[String]) -> Result<(u64, What), String> {
    let (id, rest) = args.split_first().ok_or("name the task")?;
    let id = id.parse().map_err(|_| format!("`{id}` is no task id"))?;
    let what = match rest.split_first().map(|(f, rest)| (f.as_str(), rest)) {
        None => What::Files,
        Some(("--plan", [])) => What::Plan,
        Some(("--diff", paths)) if !paths.iter().any(|p| p.starts_with("--")) => {
            What::Diff(paths.to_vec())
        }
        Some((other, _)) => return Err(format!("bad arguments after the task: `{other}`")),
    };
    Ok((id, what))
}

/// What git says in `dir`; None when it fails.
pub(crate) fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let mut cmd = Command::new("git");
    let out = cmd.arg("-C").arg(dir).args(args).output().ok()?;
    let said = String::from_utf8_lossy(&out.stdout).trim_end().to_string();
    out.status.success().then_some(said)
}

/// The repositories the commits of the task may be in: its projects, else the home folder of its `.tf`.
fn repositories(task: &Task, home: &Path) -> Vec<PathBuf> {
    if task.projects.is_empty() {
        return vec![home.to_path_buf()];
    }
    let of = |p: &String| home.join(p.trim_start_matches('/'));
    task.projects.iter().map(of).collect()
}

/// The first of the repositories that has the commit.
fn holds<'a>(repositories: &'a [PathBuf], hash: &str) -> Option<&'a PathBuf> {
    let commit = format!("{hash}^{{commit}}");
    let has = |dir: &&PathBuf| git(dir, &["cat-file", "-e", &commit]).is_some();
    repositories.iter().find(has)
}

/// The commits of the task, each with its files or, with `diff`, with its changes in these files.
fn commits(task: &Task, repositories: &[PathBuf], diff: Option<&[String]>) -> String {
    if task.commits.is_empty() {
        return "no commit is written on the task".into();
    }
    let one = |hash: &String| {
        let Some(dir) = holds(repositories, hash) else {
            let dirs: Vec<String> = repositories
                .iter()
                .map(|r| r.display().to_string())
                .collect();
            return format!("commit {hash} is not in {}", dirs.join(", "));
        };
        let what = match diff {
            Some(_) => "--patch",
            None => "--stat=120,100,10",
        };
        let format = "--format=commit %h %s";
        let mut args = vec![
            "show",
            "--no-color",
            "--first-parent",
            "-m",
            what,
            format,
            hash,
        ];
        args.push("--");
        args.extend(diff.unwrap_or_default().iter().map(String::as_str));
        match git(dir, &args) {
            // git says nothing of a commit that did not change the named files
            Some(said) if said.is_empty() => format!("commit {hash} changed none of these files"),
            Some(said) => said,
            None => format!("commit {hash} cannot be read"),
        }
    };
    let all: Vec<String> = task.commits.iter().map(one).collect();
    all.join("\n\n")
}

/// The plan the owner approved for the task `id`, among what its session said: the last one before the time
/// of its first commit, or with no commit the last one that names it.
fn approved(said: &[Entry], id: u64, first: Option<u64>) -> Option<&str> {
    let id = id.to_string();
    let mut plans = said
        .iter()
        .rev()
        .filter(|e| e.kind == Kind::Plan && e.head == "approved" && !e.text.is_empty());
    let plan = plans.find(|e| match first {
        Some(at) => e.at <= at,
        None => e.text.contains(&id),
    });
    plan.map(|e| e.text.as_str())
}

fn plan(task: &Task, id: u64, repositories: &[PathBuf], home: &Path) -> String {
    let Some(session) = &task.session else {
        return "no session is written on the task".into();
    };
    let (said, ..) = Reader::new(home).read(session, None);
    if said.is_empty() {
        return format!("the session {session} has no transcript on this machine");
    }
    let time = |hash: &String| {
        let dir = holds(repositories, hash)?;
        git(dir, &["show", "-s", "--format=%at", hash])?
            .parse()
            .ok()
    };
    let first = task.commits.iter().filter_map(time).min();
    match approved(&said, id, first) {
        Some(plan) => plan.to_string(),
        None => format!("the session {session} has no approved plan of the task"),
    }
}

fn work(id: u64, what: &What) -> Result<String, String> {
    let (path, doc, others) = tfmd::load_all("work", None)?;
    let all = others.with(&doc);
    let at = all
        .find(id)
        .ok_or(format!("tf work: no task with id {id}"))?;
    let path = others.file.get(&id).unwrap_or(&path);
    let home = path.parent().and_then(Path::parent);
    let home = home.ok_or("tf work: the tf.md is in no .tf")?;
    let task = &all.tasks[at];
    let repositories = repositories(task, home);
    Ok(match what {
        What::Files => commits(task, &repositories, None),
        What::Diff(paths) => commits(task, &repositories, Some(paths)),
        What::Plan => {
            let user = index::home().ok_or("tf work: $HOME is not set")?;
            plan(task, id, &repositories, &user)
        }
    })
}

pub fn run(args: &[String]) -> ExitCode {
    let (id, what) = match parse(args) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("tf work: {e}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    match work(id, &what) {
        Ok(said) => {
            println!("{said}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_arguments() {
        let p = |a: &str| parse(&a.split_whitespace().map(String::from).collect::<Vec<_>>());
        assert_eq!(p("1"), Ok((1, What::Files)));
        assert_eq!(p("1 --plan"), Ok((1, What::Plan)));
        assert_eq!(p("1 --diff"), Ok((1, What::Diff(vec![]))));
        let paths = vec!["a".to_string(), "b/c".to_string()];
        assert_eq!(p("1 --diff a b/c"), Ok((1, What::Diff(paths))));
        for bad in ["", "x", "1 2", "1 --plan x", "1 --diff --plan", "--diff 1"] {
            assert!(p(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_plan_is_the_last_approved_one_before_the_work() {
        let entry = |at, kind, head: &str, text: &str| Entry {
            pos: at,
            at,
            kind,
            head: head.into(),
            text: text.into(),
        };
        let said = [
            entry(1, Kind::Plan, "approved", "first, of 77"),
            entry(5, Kind::Plan, "not approved", "a try"),
            entry(6, Kind::Plan, "approved", "second"),
            entry(7, Kind::Agent, "", "77"),
            entry(9, Kind::Plan, "approved", "third"),
        ];
        assert_eq!(approved(&said, 77, Some(8)), Some("second"));
        assert_eq!(approved(&said, 77, Some(5)), Some("first, of 77"));
        assert_eq!(approved(&said, 77, Some(0)), None);
        assert_eq!(approved(&said, 77, None), Some("first, of 77"));
        assert_eq!(approved(&said, 78, None), None);
    }
}
