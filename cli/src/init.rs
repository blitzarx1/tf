//! `tf init`: creates the `.tf` folder of the current project.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::{SystemTime, UNIX_EPOCH};
use std::{env, fs};

/// The first task of a new `tf.md`: already done, it explains how to use tf. `{id}` is the id.
const TEMPLATE: &str = r##"## ✅ set up `tf` in this project
`{id}` `tf`

`tf init` made this `.tf` folder and this file. Tasks live here as plain markdown and your agent
works them.

<details><summary>A · A · A</summary>

A: Done: `tf init` wrote this file. Keep it in git: its log is your task history.

A: Follow-up: how to write a task.

   Add a `##` heading with a pic (⬜ a task, ❔ a question), a line with its id in backticks (a
   unix timestamp in seconds), a blank line and what you want. Or type `tf <what you want>` in
   your agent and let it write the task after you approve its plan.

A: Follow-up: how to work the tasks. Type in your agent (Claude Code, Codex):

   * `tf` works the first open task and offers to close it, commit, push the feature branch and
     merge it into the default one;
   * `tf <n>` works the first `n` open tasks in one plan;
   * `tf -t <ref>` works the task with that id or description, `tf -j <ref>` runs a 🔁 job;
   * `tf update` updates tf itself.

   Note: one `tf` per session; start a fresh session for the next task. The format is in
   `~/.tf/skill/base.md`.

</details>
"##;

/// The text of a new `tf.md`; `now` is the time of the init in unix seconds, the id of its task.
fn template(now: u64) -> String {
    TEMPLATE.replace("{id}", &now.to_string())
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// What `init_in` did, or why it did nothing.
#[derive(Debug, PartialEq)]
pub enum Outcome {
    Created(PathBuf),
    Exists(PathBuf),
}

/// The root of the git repository that holds `dir` (its own root for a worktree or a submodule),
/// or `dir` itself outside a repository.
pub fn project_root(dir: &Path) -> PathBuf {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["rev-parse", "--show-toplevel"])
        .output();
    match out {
        Ok(o) if o.status.success() => {
            let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
            if s.is_empty() {
                dir.to_path_buf()
            } else {
                PathBuf::from(s)
            }
        }
        _ => dir.to_path_buf(),
    }
}

/// Creates `<root>/.tf/tf.md`, where `root` is the project root of `dir`. Writes nothing when the
/// `.tf` exists already.
pub fn init_in(dir: &Path) -> std::io::Result<Outcome> {
    let tf = project_root(dir).join(".tf");
    if tf.exists() {
        return Ok(Outcome::Exists(tf));
    }
    fs::create_dir(&tf)?;
    fs::write(tf.join("tf.md"), template(unix_now()))?;
    Ok(Outcome::Created(tf))
}

pub fn run() -> ExitCode {
    let cwd = match env::current_dir() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("tf init: cannot read the current folder: {e}");
            return ExitCode::FAILURE;
        }
    };
    match init_in(&cwd) {
        Ok(Outcome::Created(p)) => {
            println!("created {}", p.display());
            ExitCode::SUCCESS
        }
        Ok(Outcome::Exists(p)) => {
            eprintln!("tf init: {} exists already; nothing written", p.display());
            ExitCode::FAILURE
        }
        Err(e) => {
            eprintln!("tf init: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = env::temp_dir().join(format!("tf-init-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d.canonicalize().unwrap()
    }

    fn git_init(dir: &Path) {
        let ok = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["init", "-q"])
            .status()
            .unwrap();
        assert!(ok.success());
    }

    #[test]
    fn root_of_a_git_repo_from_a_subfolder() {
        let root = tmp("git");
        git_init(&root);
        let sub = root.join("a/b");
        fs::create_dir_all(&sub).unwrap();
        assert_eq!(init_in(&sub).unwrap(), Outcome::Created(root.join(".tf")));
        assert!(root.join(".tf/tf.md").is_file());
        assert!(!sub.join(".tf").exists());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn current_folder_outside_git() {
        let dir = tmp("plain");
        assert_eq!(init_in(&dir).unwrap(), Outcome::Created(dir.join(".tf")));
        assert!(dir.join(".tf/tf.md").is_file());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn template_is_a_valid_done_task() {
        let t = template(1797245528);
        let mut lines = t.lines();
        assert_eq!(lines.next(), Some("## ✅ set up `tf` in this project"));
        assert_eq!(lines.next(), Some("`1797245528` `tf`"));
        assert!(t.ends_with("</details>\n"));
        for (i, l) in t.lines().enumerate().skip(1) {
            assert!(l.chars().count() <= 100, "line {} is too long", i + 1);
            assert_eq!(l, l.trim_end(), "line {} has trailing whitespace", i + 1);
        }
        let fields = t.lines().filter(|l| l.starts_with("A: ")).count();
        assert_eq!(fields, 3);
        assert!(t.contains("<summary>A · A · A</summary>"));
    }

    #[test]
    fn init_writes_the_template_with_a_current_id() {
        let dir = tmp("template");
        init_in(&dir).unwrap();
        let t = fs::read_to_string(dir.join(".tf/tf.md")).unwrap();
        let id: u64 = t
            .lines()
            .nth(1)
            .unwrap()
            .split('`')
            .nth(1)
            .unwrap()
            .parse()
            .unwrap();
        assert!(id.abs_diff(unix_now()) < 60);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn existing_tf_is_left_alone() {
        let dir = tmp("exists");
        fs::create_dir(dir.join(".tf")).unwrap();
        fs::write(dir.join(".tf/tf.md"), "keep").unwrap();
        assert_eq!(init_in(&dir).unwrap(), Outcome::Exists(dir.join(".tf")));
        assert_eq!(fs::read_to_string(dir.join(".tf/tf.md")).unwrap(), "keep");
        fs::remove_dir_all(&dir).unwrap();
    }
}
