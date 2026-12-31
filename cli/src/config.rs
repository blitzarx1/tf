//! `tf config`: the settings of a project, how its sessions work and end. They are one custom skill of the
//! project, `.claude/skills/tf-<project>-settings/SKILL.md` (`skills`): the agent finds and reads it as any
//! other, and this file is the only place they are in. Its list has the settings of a fixed choice, the block
//! under `## Deploy commands` the commands, and all under `## Own instructions` is free text. A setting is
//! written in place, so that what the owner wrote around it stays; a file that cannot be read is never written.

use crate::{index, skills, tfmd};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::{env, fs};

pub const USAGE: &str = "usage: tf config
       tf config <key> <value>|-
  The settings of the nearest `.tf`: how its sessions work and end. Without arguments it prints them
  and the file they are in; with a key it writes one (`-` reads the value from stdin). The file is a
  custom skill of the project, .claude/skills/tf-<project>-settings/SKILL.md, which every agent
  reads: it is made when the first setting is written, may be edited by hand, and tf never commits
  it. A file with a setting that is not known is refused, with its line. The keys:
  branch           session: a new branch for each session (default) | current: the one checked out
  push             offer: an option for the end of a session (default) | never: no option has it
  merge            offer | never: the merge into the default branch. Only a plan whose end merges may be queued:
                   with never the project has no queue, unless its branch is current
  deploy           offer | never
  deploy-commands  what a deploy runs; an empty value lets the agent look for it
  instructions     the words of the owner on how a session of the project works";

/// The settings of a fixed choice, the default first.
pub const CHOICES: [(&str, [&str; 2]); 4] = [
    ("branch", ["session", "current"]),
    ("push", ["offer", "never"]),
    ("merge", ["offer", "never"]),
    ("deploy", ["offer", "never"]),
];
pub const COMMANDS: &str = "deploy-commands";
pub const OWN: &str = "instructions";

const COMMANDS_TITLE: &str = "## Deploy commands";
const OWN_TITLE: &str = "## Own instructions";

const WHEN: &str = "Use in every session of this project, before its branch is made and before you ask in the planning how it ends: \
the branch, what the options of the end may have, the commands of the deploy and the instructions of the owner.";

/// What the settings mean, for the agent: only a project that has settings loads it.
const MEANING: &str = "\
The settings of this project (`tf config`, or `project settings` on the page).

* branch: `session`
* push: `offer`
* merge: `offer`
* deploy: `offer`

With `branch: session` a session makes a branch of its own; with `current` it commits on the branch that is
checked out and makes none. What is `never` is in no option of the end of a session, alone or with others
(a merge into the default branch pushes it too): do it only when the owner asks for it in their own words.
What is `offer` is an option, and the owner chooses it in every planning (rules 8 and 10 of `tf`).

Only a plan whose end merges may be queued: at its end the work is in the default branch, that branch is checked
out and nothing is uncommitted. With `merge: never` no plan is, unless the branch is `current`: then the work
is committed on the branch that is checked out.

## Deploy commands

What a deploy runs, in this order. When there is none, look for it as `tf-followup` says.

```sh
```

## Own instructions
";

/// The settings, by the order of `CHOICES`.
#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub choices: [String; 4],
    pub commands: String,
    pub own: String,
}

/// Where the parts of a file are: the line of each choice, the lines of the block of the commands, without
/// its fences, and the first line of the own instructions.
#[derive(Default)]
struct Places {
    choices: [Option<usize>; 4],
    commands: Option<(usize, usize)>,
    own: Option<usize>,
}

/// The file of the settings of the `.tf` in `root`.
pub fn path(root: &Path) -> PathBuf {
    let name = format!("{}settings", skills::prefix(root));
    skills::folder(root).join(name).join("SKILL.md")
}

/// The file with every setting at its default.
fn fresh(name: &str) -> String {
    let when = serde_json::Value::from(WHEN);
    format!("---\nname: {name}\ndescription: {when}\n---\n\n# {name}\n\n{MEANING}")
}

fn is_fence(line: &str) -> bool {
    line.trim_start().starts_with("```")
}

/// `<key>: <value>` of a line of the list, the value without its backticks.
fn setting(line: &str) -> Option<(&str, &str)> {
    let (key, value) = line.strip_prefix("* ")?.split_once(':')?;
    Some((key.trim(), value.trim().trim_matches('`')))
}

fn parse(text: &str, name: &str) -> Result<(Config, Places), String> {
    let (keys, body) = skills::frontmatter(text).ok_or("line 1: no frontmatter (`---`)")?;
    if keys.get("name").map(String::as_str) != Some(name) {
        return Err(format!("the `name` in its frontmatter is not `{name}`"));
    }
    let first = text[..text.len() - body.len()].lines().count();
    let mut config = Config {
        choices: CHOICES.map(|(_, of)| of[0].to_string()),
        commands: String::new(),
        own: String::new(),
    };
    let mut places = Places::default();
    let lines: Vec<&str> = text.lines().collect();
    // the list ends at the first title of a section
    let mut in_list = true;
    let mut i = first;
    while i < lines.len() {
        let line = lines[i].trim_end();
        let at = i + 1;
        if line == OWN_TITLE {
            places.own = Some(at);
            config.own = lines[at..].join("\n").trim().to_string();
            break;
        }
        if line == COMMANDS_TITLE {
            let open =
                (at..lines.len()).find(|n| is_fence(lines[*n]) || lines[*n].starts_with('#'));
            let open = open.filter(|n| is_fence(lines[*n]));
            let open = open.ok_or(format!("line {at}: no block of commands (```) under it"))?;
            let close = (open + 1..lines.len()).find(|n| is_fence(lines[*n]));
            let close = close.ok_or(format!("line {}: the block does not end", open + 1))?;
            if places.commands.replace((open + 1, close)).is_some() {
                return Err(format!("line {at}: a second `{COMMANDS_TITLE}`"));
            }
            config.commands = lines[open + 1..close].join("\n").trim().to_string();
            in_list = false;
            i = close + 1;
            continue;
        }
        in_list &= !line.starts_with("## ");
        if let Some((key, value)) = setting(line).filter(|_| in_list) {
            let n = CHOICES.iter().position(|(k, _)| *k == key);
            let n = n.ok_or(format!("line {at}: `{key}` is no setting"))?;
            let of = CHOICES[n].1;
            if !of.contains(&value) {
                let of = of.join("` or `");
                return Err(format!("line {at}: `{key}` is `{of}`, not `{value}`"));
            }
            if places.choices[n].replace(i).is_some() {
                return Err(format!("line {at}: `{key}` is there twice"));
            }
            config.choices[n] = value.to_string();
        }
        i += 1;
    }
    Ok((config, places))
}

/// `text` with the setting `key` written anew, all the rest as it was.
fn with(text: &str, name: &str, key: &str, value: &str) -> Result<String, String> {
    let (_, places) = parse(text, name)?;
    let value = value.replace("\r\n", "\n");
    let value = value.trim();
    let mut lines: Vec<String> = text.lines().map(String::from).collect();
    match key {
        COMMANDS => {
            if value.lines().any(is_fence) {
                return Err("the commands have a line that starts with ```".into());
            }
            let value: Vec<String> = value.lines().map(String::from).collect();
            match places.commands {
                Some((from, to)) => drop(lines.splice(from..to, value)),
                None => {
                    let at = places.own.map_or(lines.len(), |own| own - 1);
                    let head = [COMMANDS_TITLE, "", "```sh"].map(String::from);
                    let foot = ["```", ""].map(String::from);
                    drop(lines.splice(at..at, head.into_iter().chain(value).chain(foot)));
                }
            }
        }
        OWN => {
            match places.own {
                Some(own) => lines.truncate(own),
                None => lines.extend([String::new(), OWN_TITLE.into()]),
            }
            if !value.is_empty() {
                lines.push(String::new());
                lines.extend(value.lines().map(String::from));
            }
        }
        _ => {
            let n = CHOICES.iter().position(|(k, _)| *k == key);
            let n = n.ok_or_else(|| format!("`{key}` is no setting"))?;
            let of = CHOICES[n].1;
            if !of.contains(&value) {
                return Err(format!("`{key}` is `{}`, not `{value}`", of.join("` or `")));
            }
            let line = format!("* {key}: `{value}`");
            match places.choices[n] {
                Some(at) => lines[at] = line,
                None => {
                    let last = places.choices.iter().flatten().max();
                    let at = last.ok_or("no setting in it to write this one after")? + 1;
                    lines.insert(at, line);
                }
            }
        }
    }
    let text = lines.join("\n") + "\n";
    // what is written can be read again
    parse(&text, name)?;
    Ok(text)
}

/// The name of the skill, and the text of its file: None when there is none yet.
fn text_of(root: &Path) -> Result<(String, Option<String>), String> {
    let name = format!("{}settings", skills::prefix(root));
    let path = path(root);
    match fs::read_to_string(&path) {
        Ok(text) => Ok((name, Some(text))),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok((name, None)),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

/// The settings of the `.tf` in `root`, and whether they are written: with no file they are the defaults.
pub fn read(root: &Path) -> Result<(Config, bool), String> {
    let (name, text) = text_of(root)?;
    let there = text.is_some();
    let text = text.unwrap_or_else(|| fresh(&name));
    let said = |e| format!("{}: {e}", path(root).display());
    let (config, _) = parse(&text, &name).map_err(said)?;
    Ok((config, there))
}

/// Whether `write` would take the settings: nothing is written.
pub fn check(root: &Path, set: &[(String, String)]) -> Result<(), String> {
    let (name, text) = text_of(root)?;
    let text = text.unwrap_or_else(|| fresh(&name));
    let one = |text: String, (key, value): &(String, String)| with(&text, &name, key, value);
    set.iter().try_fold(text, one).map(|_| ())
}

/// Writes the settings, all or none of them; returns the path of the file.
pub fn write(root: &Path, set: &[(String, String)]) -> Result<PathBuf, String> {
    // one lock for the files of a `.tf`: the writers queue
    let _lock = tfmd::lock(&index::tf_md(root))?;
    let (name, text) = text_of(root)?;
    let path = path(root);
    let mut text = text.unwrap_or_else(|| fresh(&name));
    for (key, value) in set {
        text = with(&text, &name, key, value).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    let tmp = path.with_extension("md.tmp");
    let dir = path.parent().unwrap_or(root);
    fs::create_dir_all(dir)
        .and_then(|()| fs::write(&tmp, text))
        .and_then(|()| fs::rename(&tmp, &path))
        .map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(path)
}

/// What `tf config` prints.
fn shown(root: &Path) -> Result<String, String> {
    let (config, there) = read(root)?;
    let not = if there {
        ""
    } else {
        " (not written yet: these are the defaults)"
    };
    let mut out = format!("{}{not}\n", path(root).display());
    for ((key, _), value) in CHOICES.iter().zip(&config.choices) {
        out.push_str(&format!("{key}: {value}\n"));
    }
    for (key, text) in [(COMMANDS, &config.commands), (OWN, &config.own)] {
        match text.is_empty() {
            true => out.push_str(&format!("{key}: none\n")),
            false => {
                let text = text.replace('\n', "\n  ");
                out.push_str(&format!("{key}:\n  {text}\n"));
            }
        }
    }
    Ok(out)
}

pub fn run(args: &[String]) -> ExitCode {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let set = match args.as_slice() {
        [] => None,
        [key, value] => Some((key.to_string(), value.to_string())),
        _ => {
            eprintln!("tf config: bad arguments\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let done = || -> Result<String, String> {
        let root = nearest()?;
        let Some((key, mut value)) = set else {
            return shown(&root);
        };
        if value == "-" {
            value.clear();
            let read = std::io::stdin().read_to_string(&mut value);
            read.map_err(|e| format!("cannot read stdin: {e}"))?;
        }
        let path = write(&root, &[(key, value)])?;
        Ok(format!("{}\n", path.display()))
    };
    match done() {
        Ok(text) => {
            print!("{text}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("tf config: {e}");
            ExitCode::from(1)
        }
    }
}

/// The home folder of the nearest `.tf`; the one of `$HOME` has the shipped skills only, and no settings.
fn nearest() -> Result<PathBuf, String> {
    let dir = env::current_dir().map_err(|e| format!("cannot read the current folder: {e}"))?;
    let dir = fs::canonicalize(&dir).unwrap_or(dir);
    let home = index::home();
    let entries = home.as_deref().map(index::read).unwrap_or_default();
    let root = index::nearest(&dir, home.as_deref(), &entries)?;
    match Some(&root) == home.as_ref() {
        true => Err("the `.tf` of $HOME has no settings: run it in a project".into()),
        false => Ok(root),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAME: &str = "tf-app-settings";

    fn root(name: &str) -> PathBuf {
        let top = env::temp_dir().join(format!("tf-config-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&top);
        let root = top.join("app");
        fs::create_dir_all(root.join(".tf")).unwrap();
        fs::write(root.join(".tf/tf.md"), "").unwrap();
        root
    }

    fn set(root: &Path, key: &str, value: &str) -> Result<PathBuf, String> {
        write(root, &[(key.into(), value.into())])
    }

    #[test]
    fn a_setting_is_written_read_and_found_as_a_custom_skill() {
        let root = root("write");
        let (config, there) = read(&root).unwrap();
        assert!(!there && !path(&root).exists());
        assert_eq!(config.choices, ["session", "offer", "offer", "offer"]);
        assert!(config.commands.is_empty() && config.own.is_empty());
        set(&root, "deploy", "never").unwrap();
        set(&root, COMMANDS, "make build\r\nmake deploy\n").unwrap();
        set(
            &root,
            OWN,
            "* push: `x` is no setting here\n\n## Deploy commands\nask me",
        )
        .unwrap();
        set(&root, "branch", "current").unwrap();
        let (config, there) = read(&root).unwrap();
        assert!(there);
        assert_eq!(config.choices, ["current", "offer", "offer", "never"]);
        assert_eq!(config.commands, "make build\nmake deploy");
        assert!(config.own.starts_with("* push: `x`") && config.own.ends_with("ask me"));
        assert_eq!(skills::names(&root), [NAME]);
        // empty again: the file is the one of the defaults, but for the two choices
        set(&root, COMMANDS, "").unwrap();
        set(&root, OWN, " ").unwrap();
        let text = fs::read_to_string(path(&root)).unwrap();
        let want = fresh(NAME)
            .replace("branch: `session`\n", "branch: `current`\n")
            .replace("* deploy: `offer`", "* deploy: `never`");
        assert_eq!(text, want);
        fs::remove_dir_all(root.parent().unwrap()).unwrap();
    }

    #[test]
    fn what_the_owner_wrote_around_a_setting_stays() {
        let text = format!("---\nname: {NAME}\ndescription: x\n---\nmine\n\n* push: never\nmore\n\n## Why\n* a: b\n");
        let (config, _) = parse(&text, NAME).unwrap();
        assert_eq!(config.choices[1], "never");
        let text = with(&text, NAME, "merge", "never").unwrap();
        assert!(text.contains("mine\n\n* push: never\n* merge: `never`\nmore\n\n## Why\n* a: b\n"));
        let text = with(&text, NAME, OWN, "be brief").unwrap();
        let text = with(&text, NAME, COMMANDS, "make").unwrap();
        let (config, _) = parse(&text, NAME).unwrap();
        assert_eq!(
            (config.commands.as_str(), config.own.as_str()),
            ("make", "be brief")
        );
        assert!(text.contains("## Why\n* a: b\n"));
    }

    #[test]
    fn a_broken_file_is_refused_with_its_line_and_never_written() {
        let root = root("broken");
        set(&root, "push", "never").unwrap();
        let good = fs::read_to_string(path(&root)).unwrap();
        let line = good.lines().position(|l| l.starts_with("* push")).unwrap() + 1;
        for (from, to, why) in [
            (
                "* push: `never`",
                "* push: `maybe`",
                format!("line {line}: `push` is"),
            ),
            (
                "* push: `never`",
                "* pull: `never`",
                format!("line {line}: `pull` is no"),
            ),
            (
                "* push: `never`",
                "* merge: `never`",
                format!("line {}: `merge` is there twice", line + 1),
            ),
            ("```sh\n```\n", "", "no block of commands".into()),
            ("```sh\n```\n", "```sh\n", "does not end".into()),
            (
                "name: tf-app-settings",
                "name: other",
                "is not `tf-app-settings`".into(),
            ),
            ("---\n", "", "no frontmatter".into()),
        ] {
            let bad = good.replacen(from, to, 1);
            assert_ne!(bad, good);
            fs::write(path(&root), &bad).unwrap();
            let e = read(&root).unwrap_err();
            assert!(e.contains(&why) && e.contains("SKILL.md: "), "{e}");
            assert!(set(&root, "deploy", "never").is_err());
            assert_eq!(fs::read_to_string(path(&root)).unwrap(), bad);
        }
        fs::write(path(&root), &good).unwrap();
        for (key, value) in [("push", "maybe"), ("nope", "x"), (COMMANDS, "a\n```\nb")] {
            assert!(set(&root, key, value).is_err(), "{key}");
        }
        // all or none
        let two = [("merge", "never"), ("push", "x")].map(|(k, v)| (k.into(), v.into()));
        assert!(write(&root, &two).is_err());
        assert_eq!(fs::read_to_string(path(&root)).unwrap(), good);
        fs::remove_dir_all(root.parent().unwrap()).unwrap();
    }
}
