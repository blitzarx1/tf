//! `tf tags`: what the tags mean. The descriptions are in `tags.md` beside the `tf.md` they belong
//! to, written by the agents and readable by hand; which tags there are is read from the tasks. The
//! cli checks what a rule can check (there is a description, and its length); whether a task fits
//! the description of its tag is for the agent, to whom the commands that write a tag print it.

use crate::task;
use crate::tfmd::{self, parser::Document, wrap};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::{env, fs};

pub const USAGE: &str = "usage: tf tags [--tag <tag>]... [--search <text>]
       tf tags set <tag> <description>|-
  The tags of the nearest .tf and what each means, a line per tag, the one with most tasks first:
  <tag><TAB><number of tasks, in every status><TAB><description>
  A tag with none says `no description`; one that is not 10 to 30 words long says how long it is.
  --tag     only this tag (repeatable)
  --search  the tags whose name matches fuzzily, then the ones whose description has the text
  set       writes the description of a tag, 10 to 30 words (`-` reads it from stdin), to
            `.tf/tags.md`; a tag that no task has yet may be described too";

/// The words a description may have.
const WORDS: std::ops::RangeInclusive<usize> = 10..=30;

pub type Descriptions = BTreeMap<String, String>;

/// The `tags.md` beside a `tf.md`.
fn beside(tf_md: &Path) -> PathBuf {
    tf_md.with_file_name("tags.md")
}

/// The descriptions a `tags.md` holds: a `## <tag>` heading (the tag in backticks) and its text,
/// whose lines are joined. What stands before the first heading is no description.
fn parse(text: &str) -> Descriptions {
    let mut out = Descriptions::new();
    let mut tag: Option<String> = None;
    for line in text.lines() {
        if let Some(name) = line.strip_prefix("## ") {
            tag = Some(name.trim().trim_matches('`').to_string());
        } else if let Some(tag) = &tag {
            for word in line.split_whitespace() {
                let desc = out.entry(tag.clone()).or_default();
                if !desc.is_empty() {
                    desc.push(' ');
                }
                desc.push_str(word);
            }
        }
    }
    out
}

/// The text of a `tags.md`, the tags by name; `intro` is what the owner wrote before the first.
fn render(intro: &str, all: &Descriptions) -> String {
    let intro = Some(intro.trim().to_string()).filter(|i| !i.is_empty());
    let sections = all
        .iter()
        .map(|(tag, desc)| format!("## `{tag}`\n\n{}", wrap::markdown(desc).join("\n")));
    let parts: Vec<String> = intro.into_iter().chain(sections).collect();
    parts.join("\n\n") + "\n"
}

/// The text before the first heading.
fn intro(text: &str) -> &str {
    if text.starts_with("## ") {
        return "";
    }
    text.find("\n## ").map_or(text, |at| &text[..at])
}

fn read_text(tf_md: &Path) -> Result<String, String> {
    let path = beside(tf_md);
    match fs::read_to_string(&path) {
        Ok(text) => Ok(text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

/// The descriptions beside the `tf.md` at `tf_md`; no file is no descriptions.
pub fn read(tf_md: &Path) -> Result<Descriptions, String> {
    read_text(tf_md).map(|text| parse(&text))
}

fn words(desc: &str) -> usize {
    desc.split_whitespace().count()
}

/// `text` as a description, on one line, or why it is none.
fn check(text: &str) -> Result<String, String> {
    let n = words(text);
    if !WORDS.contains(&n) {
        return Err(format!(
            "a description has {} to {} words, this one has {n}",
            WORDS.start(),
            WORDS.end()
        ));
    }
    // it would read as the heading of another tag when it starts a line
    if text.split_whitespace().any(|w| w == "##") {
        return Err("a description has no `##`".into());
    }
    Ok(text.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// Writes the description of `tag` beside the `tf.md` at `tf_md`.
fn set(tf_md: &Path, tag: &str, desc: &str) -> Result<PathBuf, String> {
    task::check_tag(tag)?;
    let desc = check(desc)?;
    // one lock for the files of a `.tf`: the writers queue
    let _lock = tfmd::lock(tf_md)?;
    let text = read_text(tf_md)?;
    let mut all = parse(&text);
    all.insert(tag.to_string(), desc);
    let path = beside(tf_md);
    let tmp = path.with_extension("md.tmp");
    fs::write(&tmp, render(intro(&text), &all))
        .and_then(|()| fs::rename(&tmp, &path))
        .map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(path)
}

/// The description as it is printed: what is wrong with it is said.
fn shown(desc: Option<&String>) -> String {
    match desc {
        None => "no description".into(),
        Some(d) if WORDS.contains(&words(d)) => d.clone(),
        Some(d) => format!(
            "{d} ({} words: it should have {} to {})",
            words(d),
            WORDS.start(),
            WORDS.end()
        ),
    }
}

/// The lines of `tf tags`: the tags of the tasks and the described ones.
fn rows(doc: &Document, all: &Descriptions, only: &[String], search: Option<&str>) -> Vec<String> {
    let mut count: BTreeMap<&str, usize> = all.keys().map(|t| (t.as_str(), 0)).collect();
    for t in &doc.tasks {
        let tags: HashSet<&str> = t.tags.iter().map(String::as_str).collect();
        for tag in tags {
            *count.entry(tag).or_default() += 1;
        }
    }
    let mut found: Vec<_> = count
        .into_iter()
        .filter(|(tag, _)| only.is_empty() || only.iter().any(|o| o == tag))
        .filter_map(|(tag, n)| {
            let desc = all.get(tag);
            let text = desc.map_or("", String::as_str);
            let score = tf_search::task(search.unwrap_or(""), "", tag, text)?;
            Some((score, std::cmp::Reverse(n), tag, desc))
        })
        .collect();
    found.sort();
    found
        .into_iter()
        .map(|(_, n, tag, desc)| format!("{tag}\t{}\t{}", n.0, shown(desc)))
        .collect()
}

/// What a command that writes `tags` prints, for the agent to compare the task with.
fn reminder(all: &Descriptions, tags: &[String]) -> String {
    let mut out = String::new();
    let mut seen = HashSet::new();
    for tag in tags.iter().filter(|t| seen.insert(*t)) {
        let said = match all.get(tag) {
            None => format!("no description: tf tags set {tag} \"<10 to 30 words>\""),
            some => shown(some),
        };
        out.push_str(&format!("tag {tag}: {said}\n"));
    }
    out
}

/// Prints the descriptions of the tags a command was given, from the nearest `.tf`. It is no part
/// of the work of the command: what cannot be read is only said.
pub fn remind(tags: &[String]) {
    if tags.is_empty() {
        return;
    }
    match nearest().and_then(|path| read(&path)) {
        Ok(all) => print!("{}", reminder(&all, tags)),
        Err(e) => eprintln!("tf tags: {e}"),
    }
}

fn nearest() -> Result<PathBuf, String> {
    let cwd = env::current_dir().map_err(|e| e.to_string())?;
    tfmd::find_tf_md(&cwd)
}

#[derive(Debug, PartialEq)]
enum Cmd {
    List(Vec<String>, Option<String>),
    Set(String, String),
}

fn parse_args(
    args: &[String],
    stdin: impl FnOnce() -> Result<String, String>,
) -> Result<Cmd, String> {
    if args.first().is_some_and(|a| a == "set") {
        return match &args[1..] {
            [tag, dash] if dash == "-" => Ok(Cmd::Set(tag.clone(), stdin()?)),
            [tag, desc @ ..] if !desc.is_empty() => Ok(Cmd::Set(tag.clone(), desc.join(" "))),
            _ => Err("`set` needs a tag and its description".into()),
        };
    }
    let (mut only, mut search) = (vec![], None);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut value = || it.next().cloned().ok_or(format!("missing value for {a}"));
        match a.as_str() {
            "--tag" => only.push(value()?),
            "--search" => search = Some(value()?),
            _ => return Err(format!("unknown argument {a}")),
        }
    }
    Ok(Cmd::List(only, search))
}

pub fn run(args: &[String]) -> ExitCode {
    let cmd = match parse_args(args, task::read_stdin) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("tf tags: {e}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let said = nearest().and_then(|path| match cmd {
        Cmd::Set(tag, desc) => {
            let file = set(&path, &tag, &desc)?;
            Ok(vec![
                format!("described {tag}"),
                format!("updated {}", file.display()),
            ])
        }
        Cmd::List(only, search) => {
            let doc = tfmd::load_path("tags", &path, None)?;
            Ok(rows(&doc, &read(&path)?, &only, search.as_deref()))
        }
    });
    match said {
        Ok(lines) => {
            lines.iter().for_each(|l| println!("{l}"));
            ExitCode::SUCCESS
        }
        // an error of a read names the command already
        Err(e) => {
            let e = e.strip_prefix("tf tags: ").unwrap_or(&e);
            eprintln!("tf tags: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEN: &str = "one two three four five six seven eight nine ten";

    fn all(of: &[(&str, &str)]) -> Descriptions {
        of.iter()
            .map(|(t, d)| (t.to_string(), d.to_string()))
            .collect()
    }

    #[test]
    fn the_file_reads_back_as_it_was_written() {
        let long = [TEN; 3].join(" ");
        let d = all(&[("live", &long), ("cli", TEN)]);
        let text = render("", &d);
        assert!(text.starts_with("## `cli`\n\none two"), "{text}");
        assert!(text.lines().all(|l| l.chars().count() <= 100));
        assert_eq!(parse(&text), d);
        assert_eq!(render(intro(&text), &parse(&text)), text);
        // a heading by hand needs no backticks, and the words before the first one stay
        let text = "Our tags.\n\n## cli\nby\nhand\n\n## empty\n";
        assert_eq!(parse(text), all(&[("cli", "by hand")]));
        assert_eq!(
            render(intro(text), &parse(text)),
            "Our tags.\n\n## `cli`\n\nby hand\n"
        );
        assert!(parse("").is_empty());
    }

    #[test]
    fn a_description_has_10_to_30_words() {
        let of = |n: usize| check(&vec!["w"; n].join(" \n"));
        assert!(of(9).unwrap_err().contains("this one has 9"));
        assert_eq!(of(10).unwrap(), ["w"; 10].join(" "));
        assert!(of(30).is_ok());
        assert!(of(31).is_err());
        assert!(check(&format!("{TEN} ## x")).is_err());
    }

    #[test]
    fn the_tags_stand_by_their_tasks_and_a_search_puts_the_names_first() {
        let doc = Document::parse(
            "## [todo] a\n`1` `cli` `live`\n\n## [done] b\n`2` `live`\n\n## [todo] j\n`3` `!job` `live` `docs`\n",
        );
        let browser = format!("{TEN} the cli in a browser");
        let d = all(&[("live", &browser), ("new", TEN), ("docs", "too short")]);
        let r = |only: &[&str], q| {
            let only: Vec<String> = only.iter().map(|s| s.to_string()).collect();
            rows(&doc, &d, &only, q)
        };
        assert_eq!(
            r(&[], None),
            [
                format!("live\t3\t{browser}"),
                "cli\t1\tno description".into(),
                "docs\t1\ttoo short (2 words: it should have 10 to 30)".into(),
                format!("new\t0\t{TEN}"),
            ]
        );
        let names = |q| -> Vec<String> {
            let of = |l: String| l.split('\t').next().unwrap().to_string();
            r(&[], Some(q)).into_iter().map(of).collect()
        };
        // `cli` by its name, `live` by its description
        assert_eq!(names("cli"), ["cli", "live"]);
        assert_eq!(names("Browser"), ["live"]);
        assert!(names("zz").is_empty());
        assert_eq!(r(&["cli"], None), ["cli\t1\tno description"]);
    }

    #[test]
    fn the_reminder_has_each_tag_once_and_says_how_to_describe_one() {
        let tags = ["cli", "x", "cli"].map(String::from);
        assert_eq!(
            reminder(&all(&[("cli", TEN)]), &tags),
            format!("tag cli: {TEN}\ntag x: no description: tf tags set x \"<10 to 30 words>\"\n")
        );
    }

    #[test]
    fn the_arguments() {
        let p = |a: &[&str]| {
            let a: Vec<String> = a.iter().map(|s| s.to_string()).collect();
            parse_args(&a, || Ok("from stdin".into()))
        };
        assert_eq!(p(&[]), Ok(Cmd::List(vec![], None)));
        assert_eq!(
            p(&["--tag", "a", "--search", "b"]),
            Ok(Cmd::List(vec!["a".into()], Some("b".into())))
        );
        assert_eq!(
            p(&["set", "a", "b", "c"]),
            Ok(Cmd::Set("a".into(), "b c".into()))
        );
        assert_eq!(
            p(&["set", "a", "-"]),
            Ok(Cmd::Set("a".into(), "from stdin".into()))
        );
        for bad in [&["set"][..], &["set", "a"], &["--tag"], &["cli"]] {
            assert!(p(bad).is_err(), "{bad:?}");
        }
    }
}
