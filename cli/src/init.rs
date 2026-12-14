//! `tf init`: creates the `.tf` folder of the current project.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::{env, fs};

/// The template of a new `tf.md`: no tasks yet.
const TEMPLATE: &str = "";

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
    fs::write(tf.join("tf.md"), TEMPLATE)?;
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
        let ok = Command::new("git").arg("-C").arg(dir).args(["init", "-q"]).status().unwrap();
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
    fn existing_tf_is_left_alone() {
        let dir = tmp("exists");
        fs::create_dir(dir.join(".tf")).unwrap();
        fs::write(dir.join(".tf/tf.md"), "keep").unwrap();
        assert_eq!(init_in(&dir).unwrap(), Outcome::Exists(dir.join(".tf")));
        assert_eq!(fs::read_to_string(dir.join(".tf/tf.md")).unwrap(), "keep");
        fs::remove_dir_all(&dir).unwrap();
    }
}
