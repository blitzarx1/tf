//! `tf init`: creates the `.tf` folder of the current project and registers it in the index of
//! `$HOME/.tf` (`index`), which is how the other commands find it.

use crate::tfmd::World;
use crate::{codegraph, index};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::{SystemTime, UNIX_EPOCH};
use std::{env, fs};

pub const USAGE: &str = "usage: tf init [--codegraph]
  creates the .tf folder (and its tf.md) of the current project and registers its home folder in
  the index, $HOME/.tf/projects; a .tf that exists already is only registered. The other commands
  find a .tf by that index (`tf roots` prints it).
  --codegraph  also makes the codegraph index of the code, `.codegraph/` beside the `.tf`, for a `.tf`
               that exists too; `codegraph` has to be on the PATH, and git does not see the index.
               Agents ask it with `tf code`";

/// The first task of a new `tf.md`: already done, it explains how to use tf. `{id}` is the id.
const TEMPLATE: &str = r##"## [done] set up `tf` in this project
`{id}` `tf`

`tf init` made this `.tf` folder and this file. Tasks live here as plain markdown and your agent
works them.

<details><summary>A · A · A</summary>

A: Done: `tf init` wrote this file. Keep it in git: its log is your task history.

A: Follow-up: how to write a task.

   Add a `##` heading with a pic (`[todo]`: it is open), a line with its id in backticks (a unix
   timestamp in seconds; `!bug` or `!question` after it says its type), a blank line and what you
   want. Or type `tf <what you want>` in your agent and let it write the task after you approve its
   plan.

A: Follow-up: how to work the tasks. Type in Claude Code:

   * `tf` works the first open task and offers to close it, commit, push the feature branch and
     merge it into the default one;
   * `tf <n>` works the first `n` open tasks in one plan;
   * `tf -t <ref>` works the task with that id or description, `tf -j <ref>` runs a job;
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
#[cfg(test)]
pub fn init_in(dir: &Path) -> std::io::Result<Outcome> {
    init_with(dir, unix_now())
}

/// `init_in`, with `id` as the id of the first task of the new `tf.md`.
pub fn init_with(dir: &Path, id: u64) -> std::io::Result<Outcome> {
    let tf = project_root(dir).join(".tf");
    if tf.exists() {
        return Ok(Outcome::Exists(tf));
    }
    fs::create_dir(&tf)?;
    fs::write(tf.join("tf.md"), template(id))?;
    Ok(Outcome::Created(tf))
}

/// The first id from `now` on that no task of `world` has: an id is unique across the registered
/// `.tf`, also the one of the task a new `tf.md` starts with.
fn free_id(world: &World, now: u64) -> u64 {
    let taken: std::collections::HashSet<u64> = world
        .files
        .iter()
        .flat_map(|(_, doc)| doc.tasks.iter().filter_map(|t| t.id))
        .collect();
    (now..).find(|id| !taken.contains(id)).unwrap_or(now)
}

pub fn run(args: &[String]) -> ExitCode {
    let graph = match args {
        [] => false,
        [one] if one == "--codegraph" => true,
        _ => {
            eprintln!("tf init: bad arguments\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let path = env::var_os("PATH");
    if graph && codegraph::find(path.as_deref()).is_none() {
        let how = codegraph::INSTALL;
        eprintln!(
            "tf init: `codegraph` is not on the PATH, nothing written: install it with `{how}`"
        );
        return ExitCode::FAILURE;
    }
    let cwd = match env::current_dir() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("tf init: cannot read the current folder: {e}");
            return ExitCode::FAILURE;
        }
    };
    let outcome = match init_with(&cwd, free_id(&World::load("init"), unix_now())) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("tf init: {e}");
            return ExitCode::FAILURE;
        }
    };
    let (tf, created) = match &outcome {
        Outcome::Created(p) => (p, true),
        Outcome::Exists(p) => (p, false),
    };
    if created {
        println!("created {}", tf.display());
    }
    let Some(home) = index::home() else {
        eprintln!("tf init: $HOME is not set, the `.tf` is not registered");
        return ExitCode::FAILURE;
    };
    let registered = register(tf, &home);
    if graph && registered.is_ok() {
        let root = tf.parent().unwrap_or(Path::new("."));
        if matches!(registered, Ok(true)) {
            println!("registered {}", tf.display());
        }
        return match codegraph::init(root, path.as_deref()) {
            Ok(made) => {
                let what = if made { "made" } else { "exists already:" };
                println!("{what} {}", root.join(".codegraph").display());
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("tf init: {e}");
                ExitCode::FAILURE
            }
        };
    }
    match registered {
        Ok(true) => {
            println!(
                "registered {} in {}",
                tf.display(),
                index::file(&home).display()
            );
            ExitCode::SUCCESS
        }
        Ok(false) if created => ExitCode::SUCCESS,
        Ok(false) => {
            eprintln!("tf init: {} exists already; nothing written", tf.display());
            ExitCode::FAILURE
        }
        Err(e) => {
            eprintln!("tf init: {}: {e}", index::file(&home).display());
            ExitCode::FAILURE
        }
    }
}

/// Registers the home folder of the `.tf` folder `tf` in the index of `home`; true when it was not
/// there. A `.tf` without a `tf.md` is not registered, and `$HOME/.tf` never needs to be.
pub fn register(tf: &Path, home: &Path) -> std::io::Result<bool> {
    if !tf.join("tf.md").is_file() {
        return Ok(false);
    }
    let root = tf.parent().unwrap_or(Path::new("."));
    let root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    Ok(!index::add(home, &[root])?.is_empty())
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
        assert_eq!(lines.next(), Some("## [done] set up `tf` in this project"));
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
    fn init_registers_the_home_folder_once() {
        let home = tmp("register-home");
        let dir = tmp("register");
        let Outcome::Created(tf) = init_in(&dir).unwrap() else {
            panic!("not created");
        };
        assert!(register(&tf, &home).unwrap());
        assert_eq!(index::read(&home), [dir.clone()]);
        assert!(!register(&tf, &home).unwrap(), "already there");
        // the `.tf` of home is implicit, and a `.tf` with no tf.md is not a root
        fs::create_dir_all(home.join(".tf")).unwrap();
        assert!(!register(&home.join(".tf"), &home).unwrap());
        fs::write(home.join(".tf/tf.md"), "").unwrap();
        assert!(!register(&home.join(".tf"), &home).unwrap());
        assert_eq!(index::read(&home), [dir.clone()]);
        fs::remove_dir_all(&dir).unwrap();
        fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn the_first_task_gets_an_id_no_registered_file_has() {
        let doc = |text: &str| {
            (
                PathBuf::from("x"),
                crate::tfmd::parser::Document::parse(text),
            )
        };
        let world = World {
            files: vec![
                doc("## [todo] a\n`100`\n\n## [todo] b\n`102`\n"),
                doc("## [todo] c\n`101`\n"),
            ],
        };
        assert_eq!(free_id(&world, 100), 103);
        assert_eq!(free_id(&world, 99), 99);
        assert_eq!(free_id(&World::default(), 100), 100);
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
