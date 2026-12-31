//! What a call of `tf` does, in plain words: the log of a session on the live page says it in place of
//! the command. By rule, from the arguments only: the same call always reads the same.

/// The words of a call up to its first pipe, without the quotes.
fn words(call: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut word: Option<String> = None;
    let mut quote = None;
    for c in call.chars() {
        match (quote, c) {
            (Some(q), _) if q == c => quote = None,
            (None, '\'' | '"') => {
                quote = Some(c);
                word.get_or_insert_default();
            }
            (None, '|') => break,
            (None, _) if c.is_whitespace() => out.extend(word.take()),
            _ => word.get_or_insert_default().push(c),
        }
    }
    out.extend(word);
    out
}

/// The arguments of a call.
struct Args(Vec<String>);

impl Args {
    fn has(&self, names: &[&str]) -> bool {
        self.0.iter().any(|a| names.contains(&a.as_str()))
    }

    /// The values that follow each of the options `names`.
    fn all(&self, names: &[&str]) -> Vec<&str> {
        let pairs = self.0.windows(2);
        let of = pairs.filter(|w| names.contains(&w[0].as_str()));
        of.map(|w| w[1].as_str()).collect()
    }

    fn one(&self, names: &[&str]) -> Option<&str> {
        self.all(names).first().copied()
    }

    /// The ids among the arguments, or what stands for one (`$i`), but not the value of an option.
    fn ids(&self) -> Vec<&str> {
        let mut out = Vec::new();
        for (i, a) in self.0.iter().enumerate() {
            let id = a.starts_with('$') || !a.is_empty() && a.chars().all(|c| c.is_ascii_digit());
            let value = i > 0 && self.0[i - 1].starts_with("--");
            if id && !value {
                out.push(a.as_str());
            }
        }
        out
    }
}

/// `task 1`, `tasks 1 and 2`, `5 tasks`: up to three are named; `each task` for a `$i`.
fn tasks(ids: &[&str]) -> String {
    match ids {
        [] => "a task".into(),
        // a variable of the shell: the call stands in a loop
        [one] if one.starts_with('$') => "each task".into(),
        [one] => format!("task {one}"),
        [a, b] => format!("tasks {a} and {b}"),
        [a, b, c] => format!("tasks {a}, {b} and {c}"),
        more => format!("{} tasks", more.len()),
    }
}

fn list(a: &Args) -> String {
    let ids = a.all(&["--id"]);
    if a.has(&["--next"]) {
        return "find the first task to work".into();
    }
    if !ids.is_empty() {
        return match a.has(&["--full"]) {
            true => format!("read {} in full", tasks(&ids)),
            false => format!("read the header of {}", tasks(&ids)),
        };
    }
    let mut out = if let Some(q) = a.one(&["--search"]) {
        format!("search the tasks for \"{q}\"")
    } else if let Some(q) = a.one(&["-r", "--regex"]) {
        format!("find the tasks that match `{q}`")
    } else {
        match a.one(&["--state"]) {
            Some("all") => "list the tasks in every status".into(),
            Some(state) => format!("list the tasks in `{state}`"),
            None => "list the open tasks".into(),
        }
    };
    for tag in a.all(&["--tag"]) {
        out.push_str(&format!(", tagged `{tag}`"));
    }
    if let Some(kind) = a.one(&["--type"]) {
        out.push_str(&format!(", of the type `{kind}`"));
    }
    if let Some(level) = a.one(&["--priority"]) {
        out.push_str(&format!(", of {level} priority"));
    }
    if a.has(&["--all"]) {
        out.push_str(", in every project");
    }
    if let Some(n) = a.one(&["--limit"]) {
        out.push_str(&format!(", at most {n}"));
    }
    out
}

fn deps(a: &Args) -> String {
    let of = tasks(&a.ids());
    // short options may stand together: `-tv`
    let short = |c: char| {
        let mut all = a.0.iter();
        all.any(|w| w.starts_with('-') && !w.starts_with("--") && w.contains(c))
    };
    match short('r') || short('v') {
        true if a.ids().len() > 1 => format!("what {of} block"),
        true => format!("what {of} blocks"),
        false => format!("what must be done before {of}"),
    }
}

fn context(a: &Args) -> String {
    let of = tasks(&a.ids());
    match a.one(&["--level"]) {
        Some("tags") => format!("the tasks that share a tag with {of}"),
        Some("project") => format!("the rest of the project around {of}"),
        Some("all") => format!("the tasks of the other projects, for {of}"),
        _ => format!("the tasks linked to {of}"),
    }
}

fn session(a: &Args) -> String {
    let rest = a.0.get(1..).unwrap_or_default();
    let last = rest.last().map(String::as_str).unwrap_or("");
    match a.0.first().map(String::as_str) {
        Some("start") => format!("start the session of {}", tasks(&a.ids())),
        Some("end") => "end the session".into(),
        Some("finalize") => "begin the end the owner chose".into(),
        Some("picked") => "ask which tasks are picked on the page".into(),
        Some("update") if a.has(&["--add"]) => {
            format!("add {} to the session", tasks(&a.all(&["--add"])))
        }
        Some("update") => match rest.get(1) {
            Some(id) => format!("say that {} is {last}", tasks(&[id])),
            None => "update the session".into(),
        },
        _ => "tell the page about the session".into(),
    }
}

fn plan(a: &Args) -> String {
    let session = a.0.get(1).map(String::as_str).unwrap_or("-");
    let third = a.0.get(2).map(String::as_str).unwrap_or("");
    match a.0.first().map(String::as_str) {
        Some("add") => format!("propose the task \"{third}\""),
        Some("prepare") => format!("propose the rework of the draft {third}"),
        Some("list") => "read the proposals of the plan".into(),
        Some("answers") => "read the answers of the owner".into(),
        Some("changes") => "see what other agents wrote meanwhile".into(),
        Some("commit") => "write the approved plan to `tf.md`".into(),
        Some("discard") => "forget the plan".into(),
        Some("show") => format!("read the saved plan of the session {session}"),
        _ => "work on the plan".into(),
    }
}

/// A question to the index of the code; the options are left out.
fn code(a: &Args) -> String {
    let Some((cmd, rest)) = a.0.split_first() else {
        return "read how to ask the index of the code".into();
    };
    // the option that takes no value is one of a few; any other one takes the word after it
    let alone = [
        "-j",
        "--json",
        "-q",
        "--quiet",
        "--strict",
        "--stdin",
        "--symbols-only",
        "--cross-tier",
    ];
    let mut words: Vec<&str> = Vec::new();
    let mut value = false;
    for w in rest {
        if !std::mem::take(&mut value) && !w.starts_with('-') {
            words.push(w);
        } else if w.starts_with('-') {
            value = !alone.contains(&w.as_str()) && !w.contains('=');
        }
    }
    let of = match (words.is_empty(), a.one(&["-f", "--file"])) {
        (true, Some(file)) => file.to_string(),
        _ => words.join(" "),
    };
    match cmd.as_str() {
        "explore" => format!("explore the code: \"{of}\""),
        "query" => format!("find the symbols like `{of}`"),
        "node" => format!("read `{of}` in the index of the code"),
        "callers" => format!("find who calls `{of}`"),
        "callees" => format!("find what `{of}` calls"),
        "impact" => format!("see what a change of `{of}` reaches"),
        "affected" => "find the tests that a change reaches".into(),
        "status" => "see how big the index of the code is".into(),
        _ => "ask the index of the code".into(),
    }
}

/// What the call does. A call that is not known, or that asks for its help, is said so.
pub fn explain(call: &str) -> String {
    let mut words = words(call);
    // the name of the command is the first word, `tf` or its path
    let args = words.split_off(words.len().min(1));
    let mut args = args.into_iter().filter(|w| !w.contains(">&")).peekable();
    let Some(cmd) = args.next() else {
        return "show the commands of tf".into();
    };
    let a = Args(args.collect());
    if a.has(&["--help", "-h"]) || cmd == "help" {
        let of = if cmd == "help" {
            a.0.first().map(String::as_str)
        } else {
            Some(cmd.as_str())
        };
        return match of {
            Some(of) => format!("read the help of `tf {of}`"),
            None => "show the commands of tf".into(),
        };
    }
    let first = a.0.first().map(String::as_str);
    match cmd.as_str() {
        "init" => "create the `.tf` of the project".into(),
        "sync" => "find and register every `.tf`".into(),
        "roots" => "list the registered projects".into(),
        "new" if a.has(&["--batch"]) => "write new tasks".into(),
        "new" => match a.0.iter().find(|w| !w.starts_with('-')) {
            Some(title) => format!("write the new task \"{title}\""),
            None => "write a new task".into(),
        },
        "prepare" => format!("rework the task {}", first.unwrap_or("")),
        "edit" => format!("change the text of {}", first.unwrap_or("a task")),
        "todo" | "backlog" | "done" | "rip" => {
            let of = tasks(&a.ids());
            match a.has(&["--commit"]) {
                true => format!("move {of} to `{cmd}`, with its commits"),
                false => format!("move {of} to `{cmd}`"),
            }
        }
        "type" => format!("make {} a {}", tasks(&a.ids()), first.unwrap_or("task")),
        "priority" => match first {
            Some("none") => format!("take the priority off {}", tasks(&a.ids())),
            level => format!("give {} {} priority", tasks(&a.ids()), level.unwrap_or("a")),
        },
        "list" => list(&a),
        "deps" => deps(&a),
        "context" => context(&a),
        "work" => {
            let of = tasks(&a.ids());
            if a.has(&["--plan"]) {
                format!("read the approved plan of {of}")
            } else if a.has(&["--diff"]) {
                format!("read the changes made for {of}")
            } else {
                format!("see the files changed for {of}")
            }
        }
        "tags" => match (first, a.one(&["--search"])) {
            (Some("set"), _) => format!("describe the tag `{}`", a.0.get(1).map_or("", |t| t)),
            (_, Some(q)) => format!("search the tags for \"{q}\""),
            _ => "list the tags and what they mean".into(),
        },
        "live" => match first {
            Some("stop") => "stop the live view".into(),
            Some("restart") => "restart the live view".into(),
            _ => "see that the live view runs".into(),
        },
        "session" => session(&a),
        "plan" => plan(&a),
        "hook" => "tell the page what Claude Code does".into(),
        "host" => "answer for the owner of a background agent".into(),
        "resume" => "open a session of Claude Code".into(),
        "skills" => "find the custom skills".into(),
        "config" => match first {
            Some(key) => format!("write the setting `{key}` of the project"),
            None => "read the settings of the project".into(),
        },
        "code" => code(&a),
        "update" => "update tf".into(),
        "version" | "--version" => "print the version of tf".into(),
        other => format!("`tf {other}`, no command of tf"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_command_is_explained() {
        for cmd in crate::COMMANDS {
            let said = explain(&format!("tf {cmd}"));
            assert!(!said.contains("no command of tf"), "{cmd}: {said}");
        }
        assert!(explain("tf nope").contains("no command of tf"));
    }

    #[test]
    fn a_call_reads_as_what_it_does() {
        for (call, what) in [
            ("tf", "show the commands of tf"),
            (
                "tf list --full --id 1 --id 2 2>&1 | head",
                "read tasks 1 and 2 in full",
            ),
            ("\"$HOME/.tf/bin/tf\" list", "list the open tasks"),
            (
                "tf list --state all --search 'a | b' --limit 12",
                "search the tasks for \"a | b\", at most 12",
            ),
            ("tf deps -r 5", "what task 5 blocks"),
            ("tf deps -r 5 6", "what tasks 5 and 6 block"),
            ("tf deps $i", "what must be done before each task"),
            (
                "tf context 1 2 3 4 --level tags --limit 30",
                "the tasks that share a tag with 4 tasks",
            ),
            (
                "tf session update 1 2 working",
                "say that task 2 is working",
            ),
            ("tf session update 1 --add 7", "add task 7 to the session"),
            (
                "tf plan add - \"a title\" -t x",
                "propose the task \"a title\"",
            ),
            (
                "tf done 5 --commit abc",
                "move task 5 to `done`, with its commits",
            ),
            ("tf new --agent 'a b' -t c", "write the new task \"a b\""),
            ("tf work 5 --diff a.rs", "read the changes made for task 5"),
            ("tf code callers -l 5 held", "find who calls `held`"),
            (
                "tf code node -f a.rs --symbols-only",
                "read `a.rs` in the index of the code",
            ),
            (
                "tf code explore 'how it runs' | head",
                "explore the code: \"how it runs\"",
            ),
            ("tf help list", "read the help of `tf list`"),
            ("tf plan --help", "read the help of `tf plan`"),
        ] {
            assert_eq!(explain(call), what, "{call}");
        }
    }
}
