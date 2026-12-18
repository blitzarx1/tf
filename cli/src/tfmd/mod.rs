//! The `tf.md` format: lexer, parser, graph, and the lookup of the file.

pub mod graph;
pub mod lexer;
pub mod parser;
pub mod wrap;

use crate::index;
use parser::Document;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs};

/// The `tf.md` of the nearest `.tf` of `dir`, by the index of `$HOME/.tf` (`index::nearest`): the
/// registered home folder with the longest path that holds `dir`, else `$HOME/.tf`. The disk is not
/// searched for it; an unregistered `.tf` on the way is an error, and so is no `tf.md` at all.
pub fn find_tf_md(dir: &Path) -> Result<PathBuf, String> {
    let dir = fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    let home = index::home();
    let entries = home.as_deref().map(index::read).unwrap_or_default();
    index::nearest(&dir, home.as_deref(), &entries).map(|root| index::tf_md(&root))
}

/// Finds, reads and parses the `tf.md` of the current folder.
pub fn load(cmd: &str) -> Result<(PathBuf, Document), String> {
    load_ref(cmd, None)
}

/// Like `load`, but with `Some(ref)` the file is read from that git ref (`git show <ref>:<path>`),
/// never from the checkout. A `.tf` outside a git repository has no refs: the disk is read and a
/// line on stderr says the ref was ignored.
pub fn load_ref(cmd: &str, git_ref: Option<&str>) -> Result<(PathBuf, Document), String> {
    let cwd =
        env::current_dir().map_err(|e| format!("tf {cmd}: cannot read the current folder: {e}"))?;
    let path = find_tf_md(&cwd).map_err(|e| format!("tf {cmd}: {e}"))?;
    let doc = load_path(cmd, &path, git_ref)?;
    Ok((path, doc))
}

/// Reads and parses the `tf.md` at `path`: from the disk, or from `git_ref` as `load_ref` says.
pub fn load_path(cmd: &str, path: &Path, git_ref: Option<&str>) -> Result<Document, String> {
    let text = match git_ref {
        None => read_disk(cmd, path)?,
        Some(r) => match read_at_ref(path, r).map_err(|e| format!("tf {cmd}: {e}"))? {
            Some(text) => text,
            None => {
                eprintln!(
                    "tf {cmd}: {} is not in a git repository, --ref {r} is ignored",
                    path.display()
                );
                read_disk(cmd, path)?
            }
        },
    };
    Ok(Document::parse(&text))
}

fn read_disk(cmd: &str, path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("tf {cmd}: {}: {e}", path.display()))
}

fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .map_err(|e| format!("cannot run git: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout)
            .trim_end_matches('\n')
            .to_string())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

/// The root of the git repository that holds `dir`, if any.
pub fn repo_root(dir: &Path) -> Option<PathBuf> {
    git(dir, &["rev-parse", "--show-toplevel"])
        .ok()
        .map(PathBuf::from)
}

/// The default branch of the repository, as a local ref: what `origin/HEAD` points to, else
/// `main`, else `master`. It reads local refs only, never the network.
pub fn default_branch_ref(root: &Path) -> Result<String, String> {
    if let Ok(r) = git(
        root,
        &["symbolic-ref", "--short", "refs/remotes/origin/HEAD"],
    ) {
        return Ok(r);
    }
    for b in ["main", "master"] {
        if git(
            root,
            &[
                "rev-parse",
                "--verify",
                "--quiet",
                &format!("refs/heads/{b}"),
            ],
        )
        .is_ok()
        {
            return Ok(b.to_string());
        }
    }
    Err("no default branch: origin/HEAD, main and master are not there".to_string())
}

/// The text of `path` at `git_ref`: `Ok(None)` when `path` is not in a git repository.
pub fn read_at_ref(path: &Path, git_ref: &str) -> Result<Option<String>, String> {
    let dir = path.parent().unwrap_or(Path::new("."));
    let Some(root) = repo_root(dir) else {
        return Ok(None);
    };
    let rel = path
        .canonicalize()
        .ok()
        .and_then(|p| {
            p.strip_prefix(root.canonicalize().ok()?)
                .ok()
                .map(Path::to_path_buf)
        })
        .ok_or_else(|| format!("{} is outside of its repository", path.display()))?;
    let spec = format!("{git_ref}:{}", rel.display());
    git(&root, &["show", &spec])
        .map(Some)
        .map_err(|e| format!("cannot read {} at {git_ref}: {e}", rel.display()))
}

/// Whether `path` is in the tree of `git_ref`: false for a file that is only local (untracked, or
/// not yet on that ref), and for a path outside any repository.
pub fn tracked_at_ref(path: &Path, git_ref: &str) -> bool {
    let dir = path.parent().unwrap_or(Path::new("."));
    let Some(root) = repo_root(dir) else {
        return false;
    };
    let rel = path.canonicalize().ok().and_then(|p| {
        p.strip_prefix(root.canonicalize().ok()?)
            .ok()
            .map(Path::to_path_buf)
    });
    rel.is_some_and(|rel| {
        git(
            &root,
            &["cat-file", "-e", &format!("{git_ref}:{}", rel.display())],
        )
        .is_ok()
    })
}

/// Whether `git_ref` names a commit of the repository that holds `path`.
pub fn ref_exists(path: &Path, git_ref: &str) -> bool {
    let dir = path.parent().unwrap_or(Path::new("."));
    repo_root(dir).is_some_and(|root| {
        git(
            &root,
            &[
                "rev-parse",
                "--verify",
                "--quiet",
                &format!("{git_ref}^{{commit}}"),
            ],
        )
        .is_ok()
    })
}

/// Writes the document back through a temporary file in the same folder.
pub fn save(path: &Path, doc: &Document) -> std::io::Result<()> {
    let tmp = path.with_extension("md.tmp");
    fs::write(&tmp, doc.render())?;
    fs::rename(tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sh(dir: &Path, args: &[&str]) {
        let ok = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["-c", "user.name=t", "-c", "user.email=t@t"])
            .args(args)
            .status()
            .unwrap()
            .success();
        assert!(ok, "git {args:?}");
    }

    fn scratch(name: &str) -> PathBuf {
        let d = env::temp_dir().join(format!("tf-ref-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join(".tf")).unwrap();
        d
    }

    #[test]
    fn a_ref_gives_the_committed_file_not_the_checkout() {
        let d = scratch("ref");
        let f = d.join(".tf/tf.md");
        sh(&d, &["init", "-q", "-b", "main"]);
        fs::write(&f, "## ⬜ committed\n`1`\n").unwrap();
        sh(&d, &["add", "."]);
        sh(&d, &["commit", "-q", "-m", "one"]);
        fs::write(&f, "## ⬜ edited\n`2`\n").unwrap();
        assert!(read_at_ref(&f, "HEAD")
            .unwrap()
            .unwrap()
            .contains("committed"));
        assert!(read_at_ref(&f, "main")
            .unwrap()
            .unwrap()
            .contains("committed"));
        assert!(fs::read_to_string(&f).unwrap().contains("edited"));
        let e = read_at_ref(&f, "nope").unwrap_err();
        assert!(e.contains("nope") && e.contains(".tf/tf.md"), "{e}");
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_file_missing_in_the_ref_is_an_error_and_no_repo_is_none() {
        let d = scratch("missing");
        sh(&d, &["init", "-q", "-b", "main"]);
        sh(&d, &["commit", "-q", "--allow-empty", "-m", "empty"]);
        let f = d.join(".tf/tf.md");
        fs::write(&f, "## ⬜ a\n`1`\n").unwrap();
        assert!(read_at_ref(&f, "HEAD").is_err());
        assert!(!tracked_at_ref(&f, "HEAD"));
        sh(&d, &["add", "."]);
        sh(&d, &["commit", "-q", "-m", "tf"]);
        assert!(tracked_at_ref(&f, "HEAD"));
        fs::remove_dir_all(&d).unwrap();
        let d = scratch("norepo");
        let f = d.join(".tf/tf.md");
        fs::write(&f, "## ⬜ a\n`1`\n").unwrap();
        assert_eq!(read_at_ref(&f, "main").unwrap(), None);
        assert!(!tracked_at_ref(&f, "main"));
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn the_default_branch_is_origin_head_then_main_then_master() {
        let d = scratch("default");
        sh(&d, &["init", "-q", "-b", "trunk"]);
        sh(&d, &["commit", "-q", "--allow-empty", "-m", "x"]);
        assert!(default_branch_ref(&d).is_err());
        sh(&d, &["branch", "master"]);
        assert_eq!(default_branch_ref(&d).unwrap(), "master");
        sh(&d, &["branch", "main"]);
        assert_eq!(default_branch_ref(&d).unwrap(), "main");
        sh(&d, &["update-ref", "refs/remotes/origin/trunk", "HEAD"]);
        sh(
            &d,
            &[
                "symbolic-ref",
                "refs/remotes/origin/HEAD",
                "refs/remotes/origin/trunk",
            ],
        );
        assert_eq!(default_branch_ref(&d).unwrap(), "origin/trunk");
        fs::remove_dir_all(d).unwrap();
    }
}
