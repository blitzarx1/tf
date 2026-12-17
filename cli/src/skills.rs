//! `tf skills`: the custom skills of the owner (`<.tf>/skill/<name>/SKILL.md`), found the same way
//! every time. The command walks up from the current folder, visits every `.tf` on the way up to
//! (not including) `$HOME`, and prints the skills it finds, nearest `.tf` first. `$HOME/.tf/skill` is
//! the shipped set and is never listed. It reads files and changes nothing.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::{env, fs};

pub const USAGE: &str = "usage: tf skills
  lists the custom skills of the nearest `.tf` and of every `.tf` above it, up to (not including)
  $HOME: one line per skill, nearest `.tf` first, by name inside a `.tf`:
  <name><TAB><path of SKILL.md><TAB><description>[<TAB>shadowed by <path>]
  A skill that has the name of a skill of a nearer `.tf` is shadowed by it: it is listed, marked,
  and not to be loaded. A SKILL.md with no `name` or `description` in its frontmatter is reported
  on stderr and skipped. With none found it prints nothing and succeeds.";

/// A custom skill: the frontmatter of its `SKILL.md`.
#[derive(Debug, PartialEq)]
struct Skill {
    name: String,
    description: String,
    path: PathBuf,
}

/// The `name` and the `description` of a `SKILL.md`: the `key: value` lines of its frontmatter (the
/// block between the first two `---` lines). Quotes around a value are removed.
fn frontmatter(text: &str) -> Option<(String, String)> {
    let mut lines = text.lines();
    if lines.next()?.trim_end() != "---" {
        return None;
    }
    let (mut name, mut description) = (None, None);
    for line in lines {
        if line.trim_end() == "---" {
            return Some((name?, description?));
        }
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let value = value.trim().trim_matches(|c| c == '"' || c == '\'').trim();
        match key.trim() {
            "name" if !value.is_empty() => name = Some(value.to_string()),
            "description" if !value.is_empty() => description = Some(value.to_string()),
            _ => {}
        }
    }
    None
}

/// The skills of one `.tf` folder, by name, and the warnings for the broken ones.
fn read_tf(tf: &Path, warnings: &mut Vec<String>) -> Vec<Skill> {
    let Ok(entries) = fs::read_dir(tf.join("skill")) else {
        return Vec::new();
    };
    let mut skills = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path().join("SKILL.md");
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        match frontmatter(&text) {
            Some((name, description)) => skills.push(Skill {
                name,
                description: description.replace(['\t', '\n'], " "),
                path,
            }),
            None => warnings.push(format!(
                "tf: {}: no `name` and `description` in the frontmatter, skipped",
                path.display()
            )),
        }
    }
    skills.sort_by(|a, b| a.name.cmp(&b.name).then(a.path.cmp(&b.path)));
    skills
}

/// The `.tf` folders from `dir` up, nearest first, stopping before `home`.
fn tf_folders(dir: &Path, home: Option<&Path>) -> Vec<PathBuf> {
    dir.ancestors()
        .take_while(|d| Some(*d) != home)
        .map(|d| d.join(".tf"))
        .filter(|tf| tf.is_dir())
        .collect()
}

/// The lines to print: every skill of every `.tf` of `dir`, nearest first, and the warnings.
fn lines(dir: &Path, home: Option<&Path>) -> (Vec<String>, Vec<String>) {
    let mut warnings = Vec::new();
    let mut seen: HashMap<String, PathBuf> = HashMap::new();
    let mut out = Vec::new();
    for tf in tf_folders(dir, home) {
        for s in read_tf(&tf, &mut warnings) {
            let mut line = format!("{}\t{}\t{}", s.name, s.path.display(), s.description);
            match seen.get(&s.name) {
                Some(nearer) => line.push_str(&format!("\tshadowed by {}", nearer.display())),
                None => {
                    seen.insert(s.name.clone(), s.path.clone());
                }
            }
            out.push(line);
        }
    }
    (out, warnings)
}

pub fn run(args: &[String]) -> ExitCode {
    if !args.is_empty() {
        eprintln!("tf skills takes no arguments\n\n{USAGE}");
        return ExitCode::from(2);
    }
    let dir = match env::current_dir() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("tf: cannot read the current folder: {e}");
            return ExitCode::from(1);
        }
    };
    // the current folder is a real path (no symlinks), so `$HOME` must be one to be found above it
    let home = env::var_os("HOME")
        .map(PathBuf::from)
        .map(|h| fs::canonicalize(&h).unwrap_or(h));
    let (out, warnings) = lines(&dir, home.as_deref());
    for w in warnings {
        eprintln!("{w}");
    }
    for l in out {
        println!("{l}");
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frontmatter_reads_name_and_description() {
        let text = "---\nname: a-b\ndescription: \"Use when x: y\"\n---\n\nbody\nname: no\n";
        assert_eq!(
            frontmatter(text),
            Some(("a-b".into(), "Use when x: y".into()))
        );
        assert_eq!(frontmatter("no frontmatter"), None);
        assert_eq!(frontmatter("---\nname: a\n---\n"), None);
        assert_eq!(frontmatter("---\nname: a\ndescription: b\n"), None);
    }
}
