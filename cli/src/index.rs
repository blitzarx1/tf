//! The index of the `.tf` folders of the machine: `$HOME/.tf/projects`, one home folder (the folder
//! that holds a `.tf`) per line, as a canonical absolute path, sorted. `$HOME` itself is never
//! written: it is implicit and comes first wherever the roots are listed. `tf init` and `tf sync`
//! write the index; every other command reads it to find the `.tf` it works, instead of walking the
//! disk: the same index and the same folder give the same file.

use std::path::{Path, PathBuf};
use std::{env, fs, io};

/// `$HOME` as a real path (no symlinks), so that it is found above a current folder.
pub fn home() -> Option<PathBuf> {
    let h = PathBuf::from(env::var_os("HOME")?);
    Some(fs::canonicalize(&h).unwrap_or(h))
}

/// The file of the index.
pub fn file(home: &Path) -> PathBuf {
    home.join(".tf").join("projects")
}

/// The `tf.md` of the `.tf` whose home folder is `root`.
pub fn tf_md(root: &Path) -> PathBuf {
    root.join(".tf").join("tf.md")
}

fn tidy(mut roots: Vec<PathBuf>, home: &Path) -> Vec<PathBuf> {
    roots.retain(|p| p != home);
    roots.sort();
    roots.dedup();
    roots
}

/// The home folders the index lists, sorted; none when there is no index.
pub fn read(home: &Path) -> Vec<PathBuf> {
    let text = fs::read_to_string(file(home)).unwrap_or_default();
    let lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
    tidy(lines.map(PathBuf::from).collect(), home)
}

/// Writes the index: sorted, each root once, through a rename.
pub fn write(home: &Path, roots: &[PathBuf]) -> io::Result<()> {
    let roots = tidy(roots.to_vec(), home);
    let text: String = roots.iter().map(|r| format!("{}\n", r.display())).collect();
    let path = file(home);
    fs::create_dir_all(home.join(".tf"))?;
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, text)?;
    fs::rename(tmp, path)
}

/// Adds `roots` to the index; returns the ones that were not in it.
pub fn add(home: &Path, roots: &[PathBuf]) -> io::Result<Vec<PathBuf>> {
    let mut all = read(home);
    let new = tidy(
        roots.iter().filter(|r| !all.contains(r)).cloned().collect(),
        home,
    );
    if !new.is_empty() {
        all.extend(new.iter().cloned());
        write(home, &all)?;
    }
    Ok(new)
}

/// Every home folder that has a `tf.md`, in the order of the index: `home` first, then `entries`.
pub fn roots(home: &Path, entries: &[PathBuf]) -> Vec<PathBuf> {
    std::iter::once(home)
        .chain(entries.iter().map(PathBuf::as_path))
        .filter(|r| tf_md(r).is_file())
        .map(Path::to_path_buf)
        .collect()
}

/// The registered home folders that hold `dir` (itself or above it) and have a `tf.md`, the nearest
/// first. `home` is one of them when it has a `tf.md`. An entry that holds `dir` but lost its
/// `tf.md` is named on stderr and left out.
pub fn chain(dir: &Path, home: Option<&Path>, entries: &[PathBuf]) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    for c in home.into_iter().chain(entries.iter().map(PathBuf::as_path)) {
        if !dir.starts_with(c) || out.iter().any(|o| o == c) {
            continue;
        }
        if tf_md(c).is_file() {
            out.push(c.to_path_buf());
        } else if Some(c) != home {
            eprintln!(
                "tf: {} is in the index but has no tf.md: run `tf sync`",
                c.join(".tf").display()
            );
        }
    }
    out.sort_by_key(|c| std::cmp::Reverse(c.components().count()));
    out
}

/// The home folder of the nearest `.tf` of `dir`: the registered one with the longest path that
/// holds `dir`, else `home` when it has a `tf.md` (also for a folder outside `home`). A `.tf` on
/// the disk between `dir` and that folder is not registered: the command must not silently work
/// another file, so it is an error that says how to register it.
pub fn nearest(dir: &Path, home: Option<&Path>, entries: &[PathBuf]) -> Result<PathBuf, String> {
    let chosen = chain(dir, home, entries).into_iter().next();
    for d in dir.ancestors() {
        if Some(d) == chosen.as_deref() {
            break;
        }
        if tf_md(d).is_file() && Some(d) != home {
            return Err(format!(
                "{} is not registered: run `tf init` there, or work from a registered project",
                d.join(".tf").display()
            ));
        }
    }
    chosen
        .or_else(|| home.filter(|h| tf_md(h).is_file()).map(Path::to_path_buf))
        .ok_or_else(|| "no .tf/tf.md found".to_string())
}

/// The name of a home folder for a reader: its path relative to `home` (`dev/app`), `~` for `home`
/// itself, the absolute path for a folder outside of it.
pub fn label(root: &Path, home: Option<&Path>) -> String {
    match home.and_then(|h| root.strip_prefix(h).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_string(),
        Some(rest) => rest.display().to_string(),
        None => root.display().to_string(),
    }
}

/// `tf roots`: the home folders of the index, one per line.
pub fn run_roots(args: &[String]) -> std::process::ExitCode {
    use std::process::ExitCode;
    if !args.is_empty() {
        eprintln!("tf roots takes no arguments\n\n{ROOTS_USAGE}");
        return ExitCode::from(2);
    }
    let Some(home) = home() else {
        eprintln!("tf roots: $HOME is not set");
        return ExitCode::FAILURE;
    };
    if tf_md(&home).is_file() {
        println!("{}", home.display());
    }
    for r in read(&home) {
        println!("{}", r.display());
    }
    ExitCode::SUCCESS
}

pub const ROOTS_USAGE: &str = "usage: tf roots
  prints the home folder of every registered `.tf`, one absolute path per line: $HOME first when
  it has a tf.md, then the index ($HOME/.tf/projects) in its sorted order. The tf.md of a root is
  <root>/.tf/tf.md. It reads the index only, never the file tree: `tf init` registers a `.tf`,
  `tf sync` finds the ones that are not registered.";

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A temp tree, as a real path: the tmp folder of macOS is a symlink.
    pub fn tmp(name: &str) -> PathBuf {
        let d = env::temp_dir().join(format!("tf-index-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d.canonicalize().unwrap()
    }

    /// Makes `<root>/<dir>/.tf/tf.md` and returns `<root>/<dir>`.
    pub fn project(root: &Path, dir: &str) -> PathBuf {
        let d = root.join(dir);
        fs::create_dir_all(d.join(".tf")).unwrap();
        fs::write(tf_md(&d), "## [todo] a\n`1`\n").unwrap();
        d
    }

    #[test]
    fn the_index_is_sorted_and_has_each_root_once_and_never_home() {
        let home = tmp("sorted");
        let (b, a) = (home.join("b"), home.join("a"));
        assert_eq!(
            add(&home, &[b.clone(), a.clone(), b.clone(), home.clone()]).unwrap(),
            [a.clone(), b.clone()]
        );
        assert_eq!(read(&home), [a.clone(), b.clone()]);
        assert_eq!(
            fs::read_to_string(file(&home)).unwrap(),
            format!("{}\n{}\n", a.display(), b.display())
        );
        // what is there already is not added again
        assert_eq!(add(&home, &[a.clone()]).unwrap(), Vec::<PathBuf>::new());
        let c = home.join("a/c");
        assert_eq!(add(&home, &[c.clone()]).unwrap(), [c.clone()]);
        assert_eq!(read(&home), [a, c, b]);
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn a_label_is_relative_to_home() {
        let home = Path::new("/h/me");
        assert_eq!(label(Path::new("/h/me/dev/app"), Some(home)), "dev/app");
        assert_eq!(label(home, Some(home)), "~");
        assert_eq!(label(Path::new("/opt/x"), Some(home)), "/opt/x");
        assert_eq!(label(Path::new("/opt/x"), None), "/opt/x");
    }

    #[test]
    fn no_index_is_no_roots() {
        let home = tmp("none");
        assert_eq!(read(&home), Vec::<PathBuf>::new());
        assert_eq!(roots(&home, &[]), Vec::<PathBuf>::new());
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn the_nearest_is_the_deepest_registered_home_that_holds_the_folder() {
        let home = tmp("nearest");
        let work = project(&home, "work");
        let proj = project(&home, "work/proj");
        let other = project(&home, "other");
        let entries = [work.clone(), proj.clone(), other.clone()];
        let h = Some(home.as_path());
        let deep = proj.join("src/x");
        fs::create_dir_all(&deep).unwrap();
        assert_eq!(nearest(&deep, h, &entries).unwrap(), proj);
        assert_eq!(nearest(&proj, h, &entries).unwrap(), proj);
        assert_eq!(nearest(&work.join("docs"), h, &entries).unwrap(), work);
        assert_eq!(
            chain(&deep, h, &entries),
            [proj.clone(), work.clone()],
            "home has no tf.md: it is not in the chain"
        );
        // home with a tf.md is the last of the chain and the fallback, also outside of home
        project(&home, "");
        assert_eq!(chain(&deep, h, &entries), [proj, work, home.clone()]);
        assert_eq!(nearest(&home.join("plain"), h, &entries).unwrap(), home);
        let outside = tmp("nearest-outside");
        assert_eq!(nearest(&outside, h, &entries).unwrap(), home);
        assert_eq!(roots(&home, &entries)[0], home);
        fs::remove_dir_all(home).unwrap();
        fs::remove_dir_all(outside).unwrap();
    }

    #[test]
    fn an_unregistered_tf_on_the_way_is_refused() {
        let home = tmp("refused");
        let work = project(&home, "work");
        let clone = project(&home, "work/clone");
        let entries = [work.clone()];
        let h = Some(home.as_path());
        let e = nearest(&clone.join("src"), h, &entries).unwrap_err();
        assert!(
            e.contains(&clone.join(".tf").display().to_string()) && e.contains("tf init"),
            "{e}"
        );
        // registered, it is the nearest
        let entries = [work.clone(), clone.clone()];
        assert_eq!(nearest(&clone.join("src"), h, &entries).unwrap(), clone);
        // with nothing registered at all, a `.tf` on the way is refused too
        assert!(nearest(&work, h, &[]).unwrap_err().contains("tf init"));
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn nothing_registered_and_no_home_tf_is_no_file() {
        let home = tmp("nofile");
        let e = nearest(&home.join("a"), Some(&home), &[]).unwrap_err();
        assert_eq!(e, "no .tf/tf.md found");
        // an entry that lost its tf.md is left out
        let gone = home.join("gone");
        fs::create_dir_all(&gone).unwrap();
        assert!(nearest(&gone, Some(&home), std::slice::from_ref(&gone)).is_err());
        fs::remove_dir_all(home).unwrap();
    }
}
