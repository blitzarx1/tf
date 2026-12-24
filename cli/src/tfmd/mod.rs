//! The `tf.md` format: lexer, parser, graph, and the lookup of the file.

pub mod graph;
pub mod lexer;
pub mod parser;
pub mod wrap;

use crate::index;
use parser::{Document, Task};
use std::collections::{BTreeMap, HashMap, HashSet};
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

/// Finds, reads and parses the `tf.md` of the current folder: from the disk, or with `Some(ref)`
/// from that git ref (`git show <ref>:<path>`), never from the checkout. A `.tf` outside a git repository has no refs: the disk is read and a
/// line on stderr says the ref was ignored.
pub fn load_ref(cmd: &str, git_ref: Option<&str>) -> Result<(PathBuf, Document), String> {
    let cwd =
        env::current_dir().map_err(|e| format!("tf {cmd}: cannot read the current folder: {e}"))?;
    let path = find_tf_md(&cwd).map_err(|e| format!("tf {cmd}: {e}"))?;
    let doc = load_path(cmd, &path, git_ref)?;
    Ok((path, doc))
}

/// `load_ref`, and the tasks of the other registered files (read from the disk): what a command
/// that follows the links needs. Ids that two files share are named on stderr.
pub fn load_all(cmd: &str, git_ref: Option<&str>) -> Result<(PathBuf, Document, Others), String> {
    let (path, doc) = load_ref(cmd, git_ref)?;
    let world = World::load(cmd);
    world.warn_duplicates(cmd);
    let others = world.others(&path, &doc);
    Ok((path, doc, others))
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

/// The `tf.md` of every registered `.tf`, parsed, in the order of the index (`tf roots`). A link
/// may name a task of any of them, so the graph of a command is built over all: the file the
/// command works and the tasks of the others (`others`). A file that cannot be read is named on
/// stderr and left out.
#[derive(Default)]
pub struct World {
    pub files: Vec<(PathBuf, Document)>,
}

/// The tasks of the other registered files, for a command that works one file: each with a known
/// id that the file does not have, the first file in the order of the index winning an id that
/// two of them share. `file` says where each lives.
#[derive(Default)]
pub struct Others {
    pub tasks: Vec<Task>,
    pub file: HashMap<u64, PathBuf>,
}

impl World {
    /// Reads the registered files from the disk.
    pub fn load(cmd: &str) -> World {
        let Some(home) = index::home() else {
            return World::default();
        };
        let roots = index::roots(&home, &index::read(&home));
        World::of(cmd, &roots)
    }

    /// Reads the `tf.md` of `roots`.
    pub fn of(cmd: &str, roots: &[PathBuf]) -> World {
        let mut files = Vec::new();
        for root in roots {
            let path = index::tf_md(root);
            match fs::read_to_string(&path) {
                Ok(text) => files.push((path, Document::parse(&text))),
                Err(e) => eprintln!("tf {cmd}: {}: {e}", path.display()),
            }
        }
        World { files }
    }

    /// The tasks of every file but `path`, whose ids `doc` (the document of `path`, as the command
    /// read it) does not have.
    pub fn others(&self, path: &Path, doc: &Document) -> Others {
        let mut seen: HashSet<u64> = doc.tasks.iter().filter_map(|t| t.id).collect();
        let mut out = Others::default();
        for (p, d) in self.files.iter().filter(|(p, _)| p != path) {
            for t in &d.tasks {
                let Some(id) = t.id else { continue };
                if seen.insert(id) {
                    out.file.insert(id, p.clone());
                    out.tasks.push(t.clone());
                }
            }
        }
        out
    }

    /// The ids that two files share: for each pair of files (the earlier one first), how many ids
    /// and the smallest of them. An id is unique across the registered files; of the tasks that
    /// share one, a command sees the one of its own file, else the one of the earlier file.
    pub fn duplicates(&self) -> Vec<(PathBuf, PathBuf, usize, u64)> {
        let mut first: HashMap<u64, usize> = HashMap::new();
        let mut pairs: BTreeMap<(usize, usize), Vec<u64>> = BTreeMap::new();
        for (i, (_, doc)) in self.files.iter().enumerate() {
            let mut own = Vec::new();
            for id in doc.tasks.iter().filter_map(|t| t.id) {
                match first.get(&id) {
                    Some(&a) => pairs.entry((a, i)).or_default().push(id),
                    None => own.push(id),
                }
            }
            for id in own {
                first.entry(id).or_insert(i);
            }
        }
        pairs
            .into_iter()
            .map(|((a, b), ids)| {
                let min = ids.iter().copied().min().unwrap_or(0);
                (
                    self.files[a].0.clone(),
                    self.files[b].0.clone(),
                    ids.len(),
                    min,
                )
            })
            .collect()
    }

    /// Says on stderr which files share ids, a line per pair of files.
    pub fn warn_duplicates(&self, cmd: &str) {
        for (a, b, n, id) in self.duplicates() {
            eprintln!(
                "tf {cmd}: {n} task id(s) of {} are also in {} (the first: {id}): an id is unique across the registered .tf, see `tf sync`",
                b.display(),
                a.display()
            );
        }
    }
}

impl Others {
    /// `doc` and the tasks of the other files in one document: what the graph is built over.
    pub fn with(&self, doc: &Document) -> Document {
        let mut all = doc.clone();
        all.tasks.extend(self.tasks.iter().cloned());
        all
    }

    /// The home folder of the `.tf` that holds the task `id`, when it is a task of another file.
    pub fn root(&self, id: u64) -> Option<&Path> {
        self.file.get(&id)?.parent()?.parent()
    }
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

/// Takes the lock of the `tf.md` at `path`, for as long as the returned file lives: every writer
/// of a `tf.md` holds it from the read to the save, so two writers queue, in the order they ask,
/// and the second one reads what the first one wrote. The lock file is in the service folder
/// `$HOME/.tf/.locks`, never in a project.
pub fn lock(path: &Path) -> Result<fs::File, String> {
    let home = index::home().ok_or("no HOME: cannot lock tf.md")?;
    lock_in(&home, path)
}

fn lock_in(home: &Path, path: &Path) -> Result<fs::File, String> {
    let dir = home.join(".tf").join(".locks");
    fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let canon = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    // a stable name from the path (FNV-1a): the same file, the same lock, for every process
    let name = canon
        .to_string_lossy()
        .bytes()
        .fold(0xcbf29ce484222325u64, |h, b| {
            (h ^ b as u64).wrapping_mul(0x100000001b3)
        });
    let file = dir.join(format!("{name:016x}.lock"));
    let f = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&file)
        .map_err(|e| format!("{}: {e}", file.display()))?;
    f.lock().map_err(|e| format!("{}: {e}", file.display()))?;
    Ok(f)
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
    fn two_writers_of_one_file_queue_on_its_lock_and_two_files_do_not() {
        use std::sync::{Arc, Mutex};
        let home = env::temp_dir().join(format!("tf-lock-{}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        fs::create_dir_all(&home).unwrap();
        let (a, b) = (home.join("a.md"), home.join("b.md"));
        let log = Arc::new(Mutex::new(vec![]));
        let first = lock_in(&home, &a).unwrap();
        // another file is not held up
        drop(lock_in(&home, &b).unwrap());
        let t = {
            let (home, a, log) = (home.clone(), a.clone(), log.clone());
            std::thread::spawn(move || {
                let _l = lock_in(&home, &a).unwrap();
                log.lock().unwrap().push("second");
            })
        };
        std::thread::sleep(std::time::Duration::from_millis(200));
        log.lock().unwrap().push("first");
        drop(first);
        t.join().unwrap();
        assert_eq!(*log.lock().unwrap(), ["first", "second"]);
        fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn the_others_are_the_tasks_of_the_other_files_and_the_first_file_wins_an_id() {
        let file = |p: &str, text: &str| (PathBuf::from(p), Document::parse(text));
        let w = World {
            files: vec![
                file("/a/.tf/tf.md", "## [todo] a1\n`1`\n\n## [todo] a2\n`2`\n"),
                file(
                    "/b/.tf/tf.md",
                    "## [todo] b2\n`2`\n\n## [todo] b3\n`3`\\\n`<1`\n",
                ),
                file(
                    "/c/.tf/tf.md",
                    "## [todo] c3\n`3`\n\n## [todo] c4\n`4`\n\n## [todo] no id\n",
                ),
            ],
        };
        let titles =
            |o: &Others| -> Vec<String> { o.tasks.iter().map(|t| t.title.clone()).collect() };
        // from `b`: its own 2 and 3 hide those of `a` and `c`
        let o = w.others(Path::new("/b/.tf/tf.md"), &w.files[1].1);
        assert_eq!(titles(&o), ["a1", "c4"]);
        assert_eq!(o.root(1), Some(Path::new("/a")));
        assert_eq!(o.root(2), None, "its own task is not of another file");
        let g = graph::Graph::new(&o.with(&w.files[1].1));
        assert_eq!(g.next(3, graph::Dir::BlockedBy), [1]);
        // from `c`: the 2 of `a` wins over the 2 of `b`, and the 3 of `b` is hidden by its own
        let o = w.others(Path::new("/c/.tf/tf.md"), &w.files[2].1);
        assert_eq!(titles(&o), ["a1", "a2"]);
        assert_eq!(
            w.duplicates(),
            [
                ("/a/.tf/tf.md".into(), "/b/.tf/tf.md".into(), 1, 2),
                ("/b/.tf/tf.md".into(), "/c/.tf/tf.md".into(), 1, 3)
            ]
        );
    }

    #[test]
    fn a_ref_gives_the_committed_file_not_the_checkout() {
        let d = scratch("ref");
        let f = d.join(".tf/tf.md");
        sh(&d, &["init", "-q", "-b", "main"]);
        fs::write(&f, "## [todo] committed\n`1`\n").unwrap();
        sh(&d, &["add", "."]);
        sh(&d, &["commit", "-q", "-m", "one"]);
        fs::write(&f, "## [todo] edited\n`2`\n").unwrap();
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
        fs::write(&f, "## [todo] a\n`1`\n").unwrap();
        assert!(read_at_ref(&f, "HEAD").is_err());
        assert!(!tracked_at_ref(&f, "HEAD"));
        sh(&d, &["add", "."]);
        sh(&d, &["commit", "-q", "-m", "tf"]);
        assert!(tracked_at_ref(&f, "HEAD"));
        fs::remove_dir_all(&d).unwrap();
        let d = scratch("norepo");
        let f = d.join(".tf/tf.md");
        fs::write(&f, "## [todo] a\n`1`\n").unwrap();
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
