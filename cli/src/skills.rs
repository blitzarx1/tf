//! `tf skills`: the custom skills of the owner (`<.tf>/skill/<name>/SKILL.md`), found the same way
//! every time. The command takes from the index (`index`) every registered `.tf` whose home folder
//! holds the current folder, `$HOME/.tf` not included, and prints the skills it finds, nearest
//! `.tf` first. `$HOME/.tf/skill` is the shipped set and is never listed. It reads files and
//! changes nothing.

use crate::index;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::{env, fs};

pub const USAGE: &str = "usage: tf skills
  lists the custom skills of the nearest `.tf` and of every registered `.tf` above it (the index
  of `tf roots`), up to (not including) $HOME: one line per skill, nearest `.tf` first, by name
  inside a `.tf`:
  <name><TAB><path of SKILL.md><TAB><description>[<TAB>shadowed by <path>]
  A skill that has the name of a skill of a nearer `.tf` is shadowed by it: it is listed, marked,
  and not to be loaded. A SKILL.md with no `name` or `description` in its frontmatter is reported
  on stderr and skipped. With none found it prints nothing and succeeds. A `.tf` on the way that
  is not registered is an error: `tf init` registers it.";

/// A custom skill: the frontmatter of its `SKILL.md`.
#[derive(Debug, PartialEq)]
struct Skill {
    name: String,
    description: String,
    path: PathBuf,
}

/// The frontmatter of a markdown file: the `key: value` lines of the block between its first two `---`
/// lines, and the text below it. Quotes around a value are removed. None when there is no such block.
pub fn frontmatter(text: &str) -> Option<(HashMap<String, String>, &str)> {
    let mut lines = text.split_inclusive('\n');
    let first = lines.next()?;
    if first.trim_end() != "---" {
        return None;
    }
    let mut at = first.len();
    let mut keys = HashMap::new();
    for line in lines {
        at += line.len();
        if line.trim_end() == "---" {
            return Some((keys, &text[at..]));
        }
        if let Some((key, value)) = line.split_once(':') {
            let value = value.trim().trim_matches(['"', '\'']).trim();
            keys.insert(key.trim().to_string(), value.to_string());
        }
    }
    None
}

/// The `name` and the `description` of a `SKILL.md`.
fn named(text: &str) -> Option<(String, String)> {
    let (keys, _) = frontmatter(text)?;
    let some = |key: &str| keys.get(key).filter(|v| !v.is_empty()).cloned();
    Some((some("name")?, some("description")?))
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
        match named(&text) {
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

/// The `.tf` folders of the registered homes that hold `dir`, nearest first, without `home`.
fn tf_folders(dir: &Path, home: Option<&Path>, entries: &[PathBuf]) -> Vec<PathBuf> {
    index::chain(dir, home, entries)
        .into_iter()
        .filter(|root| Some(root.as_path()) != home)
        .map(|root| root.join(".tf"))
        .collect()
}

/// The lines to print: every skill of every `.tf` of `dir`, nearest first, and the warnings.
fn lines(dir: &Path, home: Option<&Path>, entries: &[PathBuf]) -> (Vec<String>, Vec<String>) {
    let mut warnings = Vec::new();
    let mut seen: HashMap<String, PathBuf> = HashMap::new();
    let mut out = Vec::new();
    for tf in tf_folders(dir, home, entries) {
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
    let dir = fs::canonicalize(&dir).unwrap_or(dir);
    let home = index::home();
    let entries = home.as_deref().map(index::read).unwrap_or_default();
    // a `.tf` on the way that is not registered would be skipped in silence: refuse instead
    if let Err(e) = index::nearest(&dir, home.as_deref(), &entries) {
        if e.contains("not registered") {
            eprintln!("tf skills: {e}");
            return ExitCode::from(1);
        }
    }
    let (out, warnings) = lines(&dir, home.as_deref(), &entries);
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
        assert_eq!(named(text), Some(("a-b".into(), "Use when x: y".into())));
        assert_eq!(named("no frontmatter"), None);
        assert_eq!(named("---\nname: a\n---\n"), None);
        assert_eq!(named("---\nname: a\ndescription: b\n"), None);
    }
}
