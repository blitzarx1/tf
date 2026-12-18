//! `tf sync`: makes the index (`index`) match the disk. It walks the file tree of `$HOME`, adds every
//! `.tf` it finds, drops the entries whose `tf.md` is gone and reports the task ids two files share
//! (an id is unique across the registered `.tf`). The walk is the same every time: the folders in
//! sorted order, no symlinks, and never into a hidden folder, `node_modules`, `target` or
//! `$HOME/Library`.

use crate::index;
use crate::tfmd::parser::Document;
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

pub const USAGE: &str = "usage: tf sync
  walks the file tree of $HOME and registers every `.tf` it finds (a folder with .tf/tf.md) in the
  index, $HOME/.tf/projects; an entry whose tf.md is gone is dropped. It prints `added <path>` and
  `removed <path>`, the task ids that two files share (`duplicate ...`: of such tasks only the one
  of the first file in the order of `tf roots` is used), and a summary. The walk goes through the
  folders in sorted order, follows no symlink and skips the hidden folders, `node_modules`,
  `target` and $HOME/Library; a `.tf` in such a place is registered with `tf init`.";

/// The folders a walk never enters, wherever they are.
const SKIP: [&str; 2] = ["node_modules", "target"];

/// The folders below `dir` that hold a `.tf/tf.md`, in sorted order; `dir` itself is not one.
fn walk(dir: &Path, top: bool, found: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut subs: Vec<PathBuf> = entries
        .flatten()
        // the type of the entry itself: a symlink to a folder is not a folder
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter(|e| {
            let name = e.file_name();
            let name = name.to_string_lossy();
            !name.starts_with('.') && !SKIP.contains(&&*name) && !(top && name == "Library")
        })
        .map(|e| e.path())
        .collect();
    subs.sort();
    for s in subs {
        if index::tf_md(&s).is_file() {
            found.push(s.clone());
        }
        walk(&s, false, found);
    }
}

/// What a sync changed: the roots it added and removed, and the index after it.
#[derive(Debug, PartialEq)]
pub struct Synced {
    pub added: Vec<PathBuf>,
    pub removed: Vec<PathBuf>,
    pub roots: Vec<PathBuf>,
}

/// Syncs the index of `home` with its file tree.
pub fn sync(home: &Path) -> std::io::Result<Synced> {
    let old = index::read(home);
    let mut found = Vec::new();
    walk(home, true, &mut found);
    let (kept, removed): (Vec<PathBuf>, Vec<PathBuf>) =
        old.iter().cloned().partition(|r| index::tf_md(r).is_file());
    let added: Vec<PathBuf> = found.into_iter().filter(|f| !old.contains(f)).collect();
    let all: Vec<PathBuf> = kept.into_iter().chain(added.iter().cloned()).collect();
    if !added.is_empty() || !removed.is_empty() {
        index::write(home, &all)?;
    }
    Ok(Synced {
        added,
        removed,
        roots: index::read(home),
    })
}

/// The ids that two files share: for each pair (the file that keeps the tasks first, in the order
/// of `roots`), how many ids and the smallest of them.
pub fn duplicates(roots: &[PathBuf]) -> Vec<(PathBuf, PathBuf, usize, u64)> {
    let mut first: HashMap<u64, usize> = HashMap::new();
    let mut pairs: BTreeMap<(usize, usize), Vec<u64>> = BTreeMap::new();
    for (i, root) in roots.iter().enumerate() {
        let Ok(text) = fs::read_to_string(index::tf_md(root)) else {
            continue;
        };
        let mut seen = Vec::new();
        for id in Document::parse(&text).tasks.iter().filter_map(|t| t.id) {
            match first.get(&id) {
                Some(&a) if a != i => pairs.entry((a, i)).or_default().push(id),
                Some(_) => {}
                None => seen.push(id),
            }
        }
        for id in seen {
            first.entry(id).or_insert(i);
        }
    }
    pairs
        .into_iter()
        .map(|((a, b), ids)| {
            (
                index::tf_md(&roots[a]),
                index::tf_md(&roots[b]),
                ids.len(),
                ids.iter().copied().min().unwrap_or(0),
            )
        })
        .collect()
}

pub fn run(args: &[String]) -> ExitCode {
    if !args.is_empty() {
        eprintln!("tf sync takes no arguments\n\n{USAGE}");
        return ExitCode::from(2);
    }
    let Some(home) = index::home() else {
        eprintln!("tf sync: $HOME is not set");
        return ExitCode::FAILURE;
    };
    let s = match sync(&home) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("tf sync: {}: {e}", index::file(&home).display());
            return ExitCode::FAILURE;
        }
    };
    for r in &s.added {
        println!("added {}", r.display());
    }
    for r in &s.removed {
        println!("removed {}", r.display());
    }
    for (a, b, n, id) in duplicates(&index::roots(&home, &s.roots)) {
        println!(
            "duplicate {n} id(s) of {} are also in {} (the first: {id}); the tasks of {} are used",
            b.display(),
            a.display(),
            a.display()
        );
    }
    println!(
        "{} registered, {} added, {} removed",
        s.roots.len(),
        s.added.len(),
        s.removed.len()
    );
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::tests::{project, tmp};

    #[test]
    fn sync_finds_the_nested_ones_and_skips_the_hidden_and_the_heavy() {
        let home = tmp("sync");
        let a = project(&home, "dev/a");
        let nested = project(&home, "dev/a/sub/b");
        let c = project(&home, "c");
        project(&home, ".hidden/x");
        project(&home, "dev/node_modules/y");
        project(&home, "dev/a/target/z");
        project(&home, "Library/w");
        let lib = project(&home, "dev/Library/v");
        // the `.tf` of home itself is implicit, and a symlink is not followed
        project(&home, "");
        #[cfg(unix)]
        std::os::unix::fs::symlink(&a, home.join("link")).unwrap();
        let s = sync(&home).unwrap();
        let all = vec![c.clone(), a.clone(), nested.clone(), lib.clone()];
        let mut sorted = all.clone();
        sorted.sort();
        assert_eq!(s.added, [c, lib, a, nested], "in the order of the walk");
        assert_eq!(s.removed, Vec::<PathBuf>::new());
        assert_eq!(s.roots, sorted);
        // a second run changes nothing
        let again = sync(&home).unwrap();
        assert_eq!((again.added.len(), again.removed.len()), (0, 0));
        assert_eq!(again.roots, sorted);
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn sync_drops_what_is_gone_and_keeps_a_registered_hidden_one() {
        let home = tmp("sync-drop");
        let a = project(&home, "a");
        let hidden = project(&home, ".cfg/h");
        let gone = home.join("gone");
        index::write(&home, &[gone.clone(), hidden.clone()]).unwrap();
        let s = sync(&home).unwrap();
        assert_eq!(s.added, [a.clone()]);
        assert_eq!(s.removed, [gone]);
        assert_eq!(s.roots, [hidden, a]);
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn duplicates_are_counted_per_pair_of_files() {
        let home = tmp("sync-dup");
        let a = project(&home, "a");
        let b = project(&home, "b");
        let c = project(&home, "c");
        fs::write(index::tf_md(&a), "## ⬜ x\n`5`\n\n## ⬜ y\n`7`\n").unwrap();
        fs::write(
            index::tf_md(&b),
            "## ⬜ x\n`7`\n\n## ⬜ y\n`5`\n\n## ⬜ z\n`9`\n",
        )
        .unwrap();
        fs::write(index::tf_md(&c), "## ⬜ x\n`9`\n\n## ⬜ y\n`3`\n").unwrap();
        assert_eq!(
            duplicates(&[a.clone(), b.clone(), c.clone()]),
            [
                (index::tf_md(&a), index::tf_md(&b), 2, 5),
                (index::tf_md(&b), index::tf_md(&c), 1, 9)
            ]
        );
        fs::remove_dir_all(home).unwrap();
    }
}
