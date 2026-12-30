//! `tf skills`: the custom skills of the owner, found the same way every time. A custom skill is a skill of
//! Claude Code, `<home>/.claude/skills/tf-<project>-<name>/SKILL.md`, where `<home>` is the home folder of
//! a `.tf` and `<project>` its name. The command takes from the index (`index`) every registered `.tf` whose
//! home folder holds the current folder, `$HOME/.tf` not included, and prints the skills it finds, nearest
//! `.tf` first. `$HOME/.tf/skill` is the shipped set and is never listed. `tf skills new` makes one.

use crate::{codegraph, index};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::{env, fs};

pub const USAGE: &str = "usage: tf skills
       tf skills new <name> -d <description>
  Lists the custom skills of the nearest `.tf` and of every registered `.tf` above it (the index
  of `tf roots`), up to (not including) $HOME: one line per skill, nearest `.tf` first, by name
  inside a `.tf`:
  <name><TAB><path of SKILL.md><TAB><description>[<TAB>shadowed by <path>]
  A custom skill is a skill of Claude Code in the home folder of the `.tf`:
  .claude/skills/tf-<project>-<name>/SKILL.md, where <project> is the name of that folder, lowercase,
  with `-` for anything but letters and digits. A skill that has the <name> of a skill of a nearer
  `.tf` is shadowed by it: it is listed, marked, and not to be loaded. A SKILL.md with no `name` or
  `description` in its frontmatter is reported on stderr and skipped, and so is one whose `name` is
  not the name of its folder. With none found it prints nothing and succeeds. A `.tf` on the way that
  is not registered is an error: `tf init` registers it. When the project has an index of its code, the
  last line is `tf code<TAB>-<TAB><what it is for>`: a command, not a skill.
  new   makes the custom skill <name> (lowercase letters, digits and `-`) of the nearest `.tf` with
        this description, and prints the path of its SKILL.md, to be written then; one that exists is
        refused";

/// A custom skill: the frontmatter of its `SKILL.md`.
#[derive(Debug, PartialEq)]
struct Skill {
    /// The one Claude Code has: `tf-<project>-<own>`.
    name: String,
    description: String,
    path: PathBuf,
    /// The part of the name the owner chose: by it a nearer skill replaces a farther one.
    own: String,
}

/// How the names of the custom skills of the `.tf` in `root` begin: `tf-<project>-`.
pub fn prefix(root: &Path) -> String {
    let name = root.file_name().unwrap_or_default().to_string_lossy();
    let name = name.to_lowercase();
    let words = name.split(|c: char| !c.is_ascii_alphanumeric());
    let words: Vec<&str> = words.filter(|w| !w.is_empty()).collect();
    format!("tf-{}-", words.join("-"))
}

/// Where Claude Code looks for the skills of the folder `root`.
pub fn folder(root: &Path) -> PathBuf {
    root.join(".claude").join("skills")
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
            // a double-quoted value has escapes, as a JSON string
            let value = value.trim();
            let value = serde_json::from_str::<String>(value)
                .unwrap_or_else(|_| value.trim_matches(['"', '\'']).trim().to_string());
            keys.insert(key.trim().to_string(), value);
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

/// The names of the custom skills of the `.tf` in `root`, as Claude Code has them.
pub fn names(root: &Path) -> Vec<String> {
    let all = read_of(root, &mut Vec::new()).into_iter();
    all.map(|s| s.name).collect()
}

/// The custom skills of the `.tf` in `root`, by name, and the warnings for the broken ones.
fn read_of(root: &Path, warnings: &mut Vec<String>) -> Vec<Skill> {
    let Ok(entries) = fs::read_dir(folder(root)) else {
        return Vec::new();
    };
    let prefix = prefix(root);
    let mut skills = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        // any other skill there is one of the project, and no concern of tf
        let own = name.strip_prefix(&prefix).filter(|own| !own.is_empty());
        let path = entry.path().join("SKILL.md");
        let (Some(own), Ok(text)) = (own, fs::read_to_string(&path)) else {
            continue;
        };
        match named(&text) {
            Some((said, _)) if said != name => warnings.push(format!(
                "tf: {}: its `name` is `{said}`, and not the one of its folder, skipped",
                path.display()
            )),
            Some((_, description)) => skills.push(Skill {
                own: own.to_string(),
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
    skills.sort_by(|a, b| a.name.cmp(&b.name));
    skills
}

/// The registered homes that hold `dir`, nearest first, without `home`.
fn homes(dir: &Path, home: Option<&Path>, entries: &[PathBuf]) -> Vec<PathBuf> {
    let all = index::chain(dir, home, entries).into_iter();
    all.filter(|root| Some(root.as_path()) != home).collect()
}

/// The folders Claude Code has to be given (`--add-dir`) to find the custom skills of `dir` when it is
/// started there: it looks in `dir` and above it up to the root of the repository only.
pub fn beyond(dir: &Path, home: Option<&Path>, entries: &[PathBuf]) -> Vec<PathBuf> {
    let repo = dir.ancestors().find(|d| d.join(".git").exists());
    let last = repo.unwrap_or(dir);
    let far = homes(dir, home, entries).into_iter();
    far.filter(|root| !root.starts_with(last))
        .filter(|root| !read_of(root, &mut Vec::new()).is_empty())
        .collect()
}

/// The lines to print: every skill of every `.tf` of `dir`, nearest first, and the warnings.
fn lines(dir: &Path, home: Option<&Path>, entries: &[PathBuf]) -> (Vec<String>, Vec<String>) {
    let mut warnings = Vec::new();
    let mut seen: HashMap<String, PathBuf> = HashMap::new();
    let mut out = Vec::new();
    for root in homes(dir, home, entries) {
        for s in read_of(&root, &mut warnings) {
            let mut line = format!("{}\t{}\t{}", s.name, s.path.display(), s.description);
            match seen.get(&s.own) {
                Some(nearer) => line.push_str(&format!("\tshadowed by {}", nearer.display())),
                None => {
                    seen.insert(s.own.clone(), s.path.clone());
                }
            }
            out.push(line);
        }
    }
    (out, warnings)
}

/// Makes the custom skill `own` of the `.tf` in `root`; returns the path of its file.
fn create(root: &Path, own: &str, description: &str) -> Result<PathBuf, String> {
    let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
    if own.is_empty() || !own.chars().all(plain) || own.starts_with('-') || own.ends_with('-') {
        return Err(format!(
            "`{own}` is no name of a skill: lowercase letters, digits and `-` between them"
        ));
    }
    let description = description.split_whitespace().collect::<Vec<_>>().join(" ");
    if description.is_empty() {
        return Err("the description is empty: it says when the skill is used".into());
    }
    let name = format!("{}{own}", prefix(root));
    let dir = folder(root).join(&name);
    let path = dir.join("SKILL.md");
    if dir.exists() {
        return Err(format!("{} exists already", dir.display()));
    }
    // a JSON string is a YAML one: the description may have a `: ` in it
    let quoted = serde_json::Value::from(description);
    let text = format!("---\nname: {name}\ndescription: {quoted}\n---\n\n# {name}\n");
    fs::create_dir_all(&dir)
        .and_then(|()| fs::write(&path, text))
        .map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(path)
}

pub fn run(args: &[String]) -> ExitCode {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let new = match args.as_slice() {
        [] => None,
        ["new", name, "-d", desc] | ["new", "-d", desc, name] => Some((*name, *desc)),
        _ => {
            eprintln!("tf skills: bad arguments\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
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
    let nearest = index::nearest(&dir, home.as_deref(), &entries);
    if let Err(e) = &nearest {
        if e.contains("not registered") {
            eprintln!("tf skills: {e}");
            return ExitCode::from(1);
        }
    }
    if let Some((name, desc)) = new {
        let root = nearest.and_then(|r| match Some(&r) == home.as_ref() {
            true => {
                Err("the `.tf` of $HOME has the shipped skills only: run it in a project".into())
            }
            false => Ok(r),
        });
        return match root.and_then(|r| create(&r, name, desc)) {
            Ok(path) => {
                println!("{}", path.display());
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("tf skills new: {e}");
                ExitCode::from(1)
            }
        };
    }
    let (out, warnings) = lines(&dir, home.as_deref(), &entries);
    for w in warnings {
        eprintln!("{w}");
    }
    for l in out {
        println!("{l}");
    }
    if codegraph::usable(&dir, home.as_deref(), &entries) {
        println!("{}", codegraph::LINE);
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

    #[test]
    fn the_prefix_is_the_folder_in_lowercase_words() {
        for (root, is) in [("/h/dev/tf", "tf-tf-"), ("/h/My App_2", "tf-my-app-2-")] {
            assert_eq!(prefix(Path::new(root)), is);
        }
    }

    #[test]
    fn only_a_home_above_the_repository_is_given_to_claude() {
        let top = env::temp_dir().join(format!("tf-beyond-{}", std::process::id()));
        let _ = fs::remove_dir_all(&top);
        let (work, app, sub) = (
            top.join("work"),
            top.join("work/app"),
            top.join("work/app/sub"),
        );
        fs::create_dir_all(app.join(".git")).unwrap();
        for d in [&work, &app, &sub] {
            fs::create_dir_all(d.join(".tf")).unwrap();
            fs::write(d.join(".tf/tf.md"), "").unwrap();
        }
        let all = [work.clone(), app.clone(), sub.clone()];
        let of = |dir: &Path| beyond(dir, Some(&top), &all);
        assert!(of(&sub).is_empty(), "no skill, nothing to give");
        create(&work, "x", "use it").unwrap();
        create(&app, "y", "use it").unwrap();
        assert_eq!(of(&sub), [work.clone()]);
        assert_eq!(of(&app), [work.clone()]);
        assert!(of(&work).is_empty());
        fs::remove_dir_all(&top).unwrap();
    }
}
