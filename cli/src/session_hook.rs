//! The session hooks: at fixed points of a session the live runs a small agent call by itself. A hook
//! is a markdown file, `<.tf>/hook/<name>.md`: its frontmatter says at which points it runs and with
//! which model, and the text below is the prompt. They are found as the custom skills are, from the
//! home folder of the session upwards, `$HOME/.tf` included, then the ones tf ships (`SHIPPED`); the
//! nearest file of a name wins, and one with an empty `on:` switches the hook off.
//!
//! The call is `claude -p` with no tools, no hooks and no transcript: it reads the session on its stdin
//! and answers with a text. When a hook runs, what it reads and how its answer is cut are rules; only
//! the words of the answer are the ones of a model.
//!
//! The hooks of Claude Code are something else: `hook`.

use crate::price;
use crate::skills::frontmatter;
use crate::transcript::{Entry, Kind};
use crate::{index, live};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use std::{fs, thread};

/// The hooks that are part of tf.
const SHIPPED: [&str; 1] = [include_str!("../../hook/title.md")];

/// The most characters a call reads.
const MOST: usize = 30_000;
/// The most characters of the tasks, of the plan and of the first message of the owner, so that there
/// is room for what was said last.
const MOST_TASKS: usize = 9_000;
const MOST_PLAN: usize = 9_000;
const MOST_FIRST: usize = 3_000;
/// The most characters of an answer that are kept.
const MOST_ANSWER: usize = 4_000;

/// How long a call may take before it is killed.
pub const LIMIT: Duration = Duration::from_secs(120);

/// A point of a session at which hooks run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Point {
    /// The planning starts.
    Planning,
    /// The plan is ready.
    Planned,
    /// The implementation is over.
    Implemented,
}

impl Point {
    const ALL: [Point; 3] = [Point::Planning, Point::Planned, Point::Implemented];

    pub fn name(self) -> &'static str {
        match self {
            Point::Planning => "planning",
            Point::Planned => "planned",
            Point::Implemented => "implemented",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hook {
    pub name: String,
    pub description: String,
    /// The points it runs at; none: it is switched off.
    pub on: Vec<Point>,
    pub model: String,
    pub prompt: String,
    /// Its file; None for one that is part of tf.
    pub path: Option<PathBuf>,
    /// The whole file.
    pub text: String,
}

impl Hook {
    /// The hook of the file `text`, or what is wrong with it.
    fn read(text: &str, path: Option<PathBuf>) -> Result<Hook, String> {
        let (keys, prompt) = frontmatter(text).ok_or("no frontmatter between two `---` lines")?;
        let of = |key: &str| keys.get(key).map(String::as_str);
        let some = |key: &str| of(key).filter(|v| !v.is_empty());
        let points = of("on").ok_or("no `on` in the frontmatter")?;
        let points = points.trim_matches(['[', ']']).split(',').map(str::trim);
        let point = |name: &str| {
            let mut all = Point::ALL.into_iter();
            let known = all.find(|p| p.name() == name);
            known.ok_or(format!(
                "`{name}` is no point: planning, planned, implemented"
            ))
        };
        let on = points.filter(|p| !p.is_empty()).map(point);
        let on = on.collect::<Result<Vec<Point>, String>>()?;
        let model = some("model").unwrap_or("haiku");
        let word = |c: char| c.is_ascii_alphanumeric() || "-._:/[]".contains(c);
        if model.starts_with('-') || !model.chars().all(word) {
            return Err(format!("`{model}` is no model"));
        }
        if prompt.trim().is_empty() && !on.is_empty() {
            return Err("no prompt below the frontmatter".into());
        }
        Ok(Hook {
            name: some("name").ok_or("no `name` in the frontmatter")?.into(),
            description: some("description").unwrap_or("").replace('\t', " "),
            on,
            model: model.into(),
            prompt: prompt.trim().into(),
            path,
            text: text.into(),
        })
    }

    /// Where it is, for a reader.
    fn place(&self) -> String {
        let path = self.path.as_ref().map(|p| p.display().to_string());
        path.unwrap_or("built in".into())
    }
}

/// The hooks for a session in `dir`, the nearest first, each with the place of the nearer one that
/// takes its place, and a line for each file that is broken and skipped.
pub fn find(
    dir: &Path,
    home: Option<&Path>,
    entries: &[PathBuf],
) -> (Vec<(Hook, Option<String>)>, Vec<String>) {
    let (mut all, mut broken): (Vec<Hook>, Vec<String>) = (Vec::new(), Vec::new());
    // `$HOME/.tf` has hooks with or without tasks of its own
    let mut roots = index::chain(dir, home, entries);
    let last = home.filter(|h| !roots.iter().any(|r| r == h));
    roots.extend(last.map(Path::to_path_buf));
    for root in roots {
        let files = fs::read_dir(root.join(".tf").join("hook"));
        let files = files.into_iter().flatten().flatten().map(|f| f.path());
        let mut files: Vec<PathBuf> = files
            .filter(|p| p.extension().is_some_and(|e| e == "md"))
            .collect();
        files.sort();
        for path in files {
            let text = fs::read_to_string(&path).map_err(|e| e.to_string());
            match text.and_then(|t| Hook::read(&t, Some(path.clone()))) {
                Ok(hook) => all.push(hook),
                Err(e) => broken.push(format!("{}: {e}, skipped", path.display())),
            }
        }
    }
    let shipped = SHIPPED.iter().map(|t| Hook::read(t, None));
    all.extend(shipped.map(|h| h.expect("a hook of tf is right")));
    let nearer = |i: usize| all[..i].iter().find(|h| h.name == all[i].name);
    let by: Vec<Option<String>> = (0..all.len()).map(|i| nearer(i).map(Hook::place)).collect();
    (all.into_iter().zip(by).collect(), broken)
}

/// What a call is about: the session as the server knows it.
#[derive(Debug, Default)]
pub struct Input {
    pub title: String,
    pub summary: String,
    /// The tasks: the id (or the key of a proposal), the title and the description.
    pub tasks: Vec<(String, String, String)>,
    pub plan: String,
    /// What was said, oldest first.
    pub log: Vec<Entry>,
}

/// The first `most` characters of `s`; a mark says that it was cut.
pub fn cut(s: &str, most: usize) -> String {
    match s.char_indices().nth(most) {
        None => s.to_string(),
        Some(_) => {
            let kept: String = s.chars().take(most.saturating_sub(1)).collect();
            format!("{}…", kept.trim_end())
        }
    }
}

/// The hook whose answer is the title and the summary of the session.
pub const TITLE: &str = "title";

/// The title and the summary in the answer of the hook `title`: a JSON object, whatever stands around
/// it (a small model likes to put it in a code fence). None when it is not that.
pub fn titled(answer: &str) -> Option<(String, String)> {
    let object = answer.get(answer.find('{')?..=answer.rfind('}')?)?;
    let v: Value = serde_json::from_str(object).ok()?;
    let line = |key: &str, most: usize| {
        let words: Vec<&str> = v[key].as_str()?.split_whitespace().collect();
        (!words.is_empty()).then(|| cut(&words.join(" "), most))
    };
    Some((line("title", 80)?, line("summary", 400)?))
}

impl Input {
    /// What the call at `point` reads: at most `MOST` characters. The first message of the owner is
    /// always there, then the newest entries of the log that fit, in the order they were said.
    pub fn text(&self, point: Point) -> String {
        let mut out = format!("point: {}\n", point.name());
        if !self.title.is_empty() {
            let now = format!("title now: {}\nsummary now: {}\n", self.title, self.summary);
            out.push_str(&now);
        }
        let task = |(id, title, text): &(String, String, String)| {
            format!("\n## {id} {title}\n\n{}\n", text.trim())
        };
        let tasks: String = self.tasks.iter().map(task).collect();
        if !tasks.is_empty() {
            out.push_str(&format!("\n# The tasks\n{}\n", cut(&tasks, MOST_TASKS)));
        }
        if !self.plan.trim().is_empty() {
            let plan = cut(self.plan.trim(), MOST_PLAN);
            out.push_str(&format!("\n# The plan\n\n{plan}\n"));
        }
        let said: Vec<&Entry> = self.log.iter().filter(|e| e.kind != Kind::Tf).collect();
        if said.is_empty() {
            return cut(&out, MOST);
        }
        out.push_str("\n# What was said\n");
        let line = |e: &Entry| {
            let head = match e.head.is_empty() {
                true => String::new(),
                false => format!(" ({})", e.head),
            };
            format!("\n{}{head}: {}\n", e.kind.name(), e.text.trim())
        };
        let first = said.iter().position(|e| e.kind == Kind::Owner);
        let mut kept: Vec<(usize, String)> = Vec::new();
        kept.extend(first.map(|i| (i, cut(&line(said[i]), MOST_FIRST))));
        let mut left = MOST.saturating_sub(out.chars().count());
        left = left.saturating_sub(kept.iter().map(|k| k.1.chars().count()).sum());
        for (i, e) in said.iter().enumerate().rev().filter(|e| Some(e.0) != first) {
            let line = line(e);
            let long = line.chars().count();
            if long <= left {
                left -= long;
                kept.push((i, line));
            }
        }
        kept.sort();
        out.extend(kept.into_iter().map(|k| k.1));
        cut(&out, MOST)
    }
}

/// The arguments of `claude` for a call: no tools, no customizations (so no hook of tf either) and no
/// transcript.
fn arguments(hook: &Hook) -> Vec<String> {
    let fixed = [
        "-p",
        "--safe-mode",
        "--tools",
        "",
        "--no-session-persistence",
    ];
    let mut args: Vec<String> = fixed.map(String::from).into();
    args.extend(["--output-format", "json", "--model", &hook.model].map(String::from));
    args.extend(["--system-prompt".to_string(), hook.prompt.clone()]);
    args
}

/// What a call gave: the answer, and what it used.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Said {
    pub text: String,
    /// The tokens as in `transcript::Usage`: the new input, the input from the cache, the output.
    pub tokens: [u64; 3],
    pub model: String,
    pub cost: Option<u64>,
}

/// The answer in what `claude --output-format json` printed.
fn answer(out: &str) -> Result<Said, String> {
    let v: Value = serde_json::from_str(out.trim()).map_err(|_| "claude gave no answer")?;
    let text = v["result"].as_str().unwrap_or("").trim();
    if v["is_error"] == true || text.is_empty() {
        let why = if text.is_empty() {
            "an empty answer"
        } else {
            text
        };
        return Err(cut(why, 200));
    }
    let u = &v["usage"];
    let n = |key: &str| u[key].as_u64().unwrap_or(0);
    let model = v["modelUsage"].as_object().and_then(|m| m.keys().next());
    let model = model.map_or("", String::as_str);
    Ok(Said {
        text: cut(text, MOST_ANSWER),
        tokens: [
            n("input_tokens") + n("cache_creation_input_tokens"),
            n("cache_read_input_tokens"),
            n("output_tokens"),
        ],
        model: price::name(model).to_string(),
        cost: price::cost(&json!({"model": model, "usage": u})),
    })
}

/// Runs the hook over `input` in the folder `dir`, with the `PATH` `path` (None: the one of this
/// process); an error says why there is no answer. After `limit` the call is killed.
pub fn call(
    hook: &Hook,
    input: String,
    dir: &Path,
    path: Option<&str>,
    limit: Duration,
) -> Result<Said, String> {
    let mut cmd = Command::new("claude");
    cmd.args(arguments(hook))
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    live::clean_env(&mut cmd, path);
    // it and what it starts are one group, which is killed as one
    std::os::unix::process::CommandExt::process_group(&mut cmd, 0);
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("cannot start `claude`: {e}"))?;
    let (stdin, stdout) = (child.stdin.take(), child.stdout.take());
    // neither side waits for the other: the input may be longer than a pipe holds
    thread::spawn(move || stdin.map(|mut s| s.write_all(input.as_bytes())));
    let read = thread::spawn(move || {
        let mut out = String::new();
        let _ = stdout.map(|mut s| s.read_to_string(&mut out));
        out
    });
    let until = Instant::now() + limit;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < until => thread::sleep(Duration::from_millis(50)),
            _ => {
                live::signal_group("-KILL", child.id());
                let _ = child.wait();
                return Err(format!("no answer in {} s", limit.as_secs_f32()));
            }
        }
    };
    let out = read.join().unwrap_or_default();
    match answer(&out) {
        Err(_) if !status.success() && out.trim().is_empty() => {
            Err(format!("`claude` ended with {status}"))
        }
        said => said,
    }
}

/// `tf session hooks [<name>]`: the hooks for the current folder, or the file of one.
pub fn print(name: Option<&str>) -> Result<(), String> {
    let dir = std::env::current_dir().map_err(|e| e.to_string())?;
    let dir = fs::canonicalize(&dir).unwrap_or(dir);
    let home = index::home();
    let entries = home.as_deref().map(index::read).unwrap_or_default();
    let (all, broken) = find(&dir, home.as_deref(), &entries);
    broken.iter().for_each(|b| eprintln!("tf: {b}"));
    if let Some(name) = name {
        let of = all.iter().find(|(h, _)| h.name == name);
        let of = of.ok_or(format!("no session hook `{name}`: `tf session hooks`"))?;
        print!("{}", of.0.text);
        return Ok(());
    }
    for (h, by) in &all {
        let on: Vec<&str> = h.on.iter().map(|p| p.name()).collect();
        let on = if on.is_empty() {
            "off".into()
        } else {
            on.join(",")
        };
        let by = by
            .as_ref()
            .map_or(String::new(), |b| format!("\tshadowed by {b}"));
        let place = h.place();
        println!(
            "{}\t{on}\t{}\t{place}\t{}{by}",
            h.name, h.model, h.description
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::tests::{project, tmp};

    fn file(on: &str, prompt: &str) -> String {
        format!("---\nname: title\ndescription: mine\non: {on}\n---\n{prompt}\n")
    }

    fn put(root: &Path, name: &str, text: &str) {
        let dir = root.join(".tf/hook");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(name), text).unwrap();
    }

    #[test]
    fn the_title_and_the_summary_are_read_from_the_json_and_cut_at_a_character() {
        let two = Some(("a b".to_string(), "it is".to_string()));
        assert_eq!(titled(r#"{"title":" a\nb ","summary":"it is"}"#), two);
        let fence = "Here:\n```json\n{\"title\":\"a b\",\"summary\":\"it is\"}\n```";
        assert_eq!(titled(fence), two);
        let empty = r#"{"title":" ","summary":"b"}"#;
        for bad in ["a title", "}{", r#"{"title":"a"}"#, empty] {
            assert_eq!(titled(bad), None, "{bad}");
        }
        let long = serde_json::json!({"title": "é".repeat(90), "summary": "ж".repeat(500)});
        let (title, summary) = titled(&long.to_string()).unwrap();
        assert_eq!((title.chars().count(), summary.chars().count()), (80, 400));
    }

    #[test]
    fn the_nearest_file_of_a_name_wins_and_a_broken_one_is_named() {
        let home = tmp("hooks");
        let (far, near) = (project(&home, "dev"), project(&home, "dev/app"));
        let entries = [far.clone(), near.clone()];
        let first = |dir: &Path| {
            let (all, broken) = find(dir, Some(&home), &entries);
            let live = all.into_iter().filter(|(_, by)| by.is_none());
            (live.map(|(h, _)| h).collect::<Vec<Hook>>(), broken)
        };
        // the one of tf, in every folder
        let (all, broken) = first(&near);
        assert_eq!((all.len(), broken.len()), (1, 0));
        assert_eq!((all[0].on.len(), all[0].model.as_str()), (3, "haiku"));
        assert_eq!(all[0].path, None);
        // `$HOME/.tf` replaces it, also with no `tf.md` there; a nearer one replaces that
        put(&home, "title.md", &file("planned", "of home"));
        assert_eq!(first(&near).0[0].prompt, "of home");
        put(&far, "title.md", &file("planned, implemented", "of dev"));
        let (all, _) = first(&near);
        assert_eq!(all[0].prompt, "of dev");
        assert_eq!(all[0].on, [Point::Planned, Point::Implemented]);
        // an empty `on` switches it off, there only
        put(&near, "title.md", &file("", ""));
        assert!(first(&near).0[0].on.is_empty());
        assert_eq!(first(&far).0[0].prompt, "of dev");
        let (all, _) = find(&near, Some(&home), &entries);
        assert_eq!(all.len(), 4);
        assert!(all[3]
            .1
            .as_ref()
            .unwrap()
            .ends_with("app/.tf/hook/title.md"));
        // a broken one is skipped and named, and the next one stands
        for bad in [
            "no frontmatter",
            &file("sometimes", "x"),
            &file("planned", ""),
            "---\nname: title\n---\nx",
            "---\nname: title\non: planned\nmodel: --tools\n---\nx",
        ] {
            put(&near, "title.md", bad);
            let (all, broken) = first(&near);
            assert_eq!(all[0].prompt, "of dev", "{bad}");
            assert!(broken[0].contains("app/.tf/hook/title.md: "), "{broken:?}");
        }
        fs::remove_dir_all(home).unwrap();
    }

    fn entry(pos: u64, kind: Kind, text: &str) -> Entry {
        Entry {
            pos,
            at: pos,
            kind,
            head: String::new(),
            text: text.into(),
        }
    }

    #[test]
    fn a_call_reads_the_first_message_and_the_newest_that_fit() {
        let long = |c: &str| c.repeat(MOST / 4);
        let mut input = Input {
            title: "the old title".into(),
            tasks: vec![("7".into(), "a seven".into(), "why".into())],
            plan: "the plan".into(),
            log: vec![
                entry(1, Kind::Agent, "hello"),
                entry(2, Kind::Owner, "do the thing"),
                entry(3, Kind::Tf, "a call"),
            ],
            ..Input::default()
        };
        for (i, c) in ["a", "b", "c", "d", "é"].iter().enumerate() {
            input.log.push(entry(10 + i as u64, Kind::Agent, &long(c)));
        }
        let text = input.text(Point::Planned);
        assert!(text.starts_with("point: planned\ntitle now: the old title\n"));
        assert!(text.contains("## 7 a seven\n\nwhy") && text.contains("the plan"));
        assert!(text.contains("owner: do the thing") && !text.contains("a call"));
        assert!(!text.contains(&long("b")) && text.contains(&long("c")));
        assert!(text.find("ccc") < text.find("ddd") && text.contains(&long("é")));
        assert!(text.chars().count() <= MOST);
        // whatever is long in it, it is never more than the limit
        input.tasks[0].2 = "t".repeat(MOST * 2);
        input.plan = "p".repeat(MOST * 2);
        input.log[1].text = "o".repeat(MOST * 2);
        let text = input.text(Point::Planned);
        assert!(text.chars().count() <= MOST);
        assert!(text.contains("owner: ooo"));
    }

    #[test]
    fn the_answer_is_read_with_what_it_used() {
        let out = r#"{"is_error":false,"result":" hi \n","usage":{"input_tokens":2,"cache_creation_input_tokens":600,"cache_read_input_tokens":5,"output_tokens":10},"modelUsage":{"claude-haiku-5-5":{}}}"#;
        let said = answer(out).unwrap();
        assert_eq!((said.text.as_str(), said.tokens), ("hi", [602, 5, 10]));
        assert_eq!(said.model, "haiku-5-5");
        assert_eq!(said.cost, Some(2 * 100 + 600 * 125 + 5 * 10 + 10 * 500));
        let bad = r#"{"is_error":true,"result":"no credit"}"#;
        assert_eq!(answer(bad).unwrap_err(), "no credit");
        assert!(answer("").is_err() && answer("{}").is_err());
    }

    #[test]
    fn a_text_is_cut_at_a_character() {
        assert_eq!(cut("ééé", 3), "ééé");
        assert_eq!(cut("éééé", 3), "éé…");
        assert_eq!(cut("a bcd", 3), "a…");
    }
}
