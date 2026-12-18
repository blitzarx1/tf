//! `tf agent` and `tf agent set <name>`: the one agent the live orchestrator starts for a play
//! that no agent listens for. It is kept in `$HOME/.tf/agent`, a plain file:
//!
//! ```text
//! agent=claude
//! ```
//!
//! A name is known when it has a profile: the two command lines that start the agent in the
//! background, up to its plan, and resume that session in a terminal. `claude` and `codex` are
//! built in; `<name>.start=` and `<name>.resume=` lines in the file give the profile of another
//! agent, or replace a built-in one. The placeholders are `{ids}` (the tasks of the play, divided
//! by spaces), `{root}` (the home folder of the project, quoted for the shell) and `{session}`
//! (the id of the session of the agent). A start line with `{session}` gets an id the
//! orchestrator makes (a UUID); an agent that names its own session prints it, and the
//! orchestrator reads it from the output (`session_in`).
//!
//! The server reads the file once, when it starts: a later `tf agent set` is for the next one.

use crate::index;
use crate::live;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

pub const USAGE: &str = "usage: tf agent
       tf agent set <name>
  The agent the one tf live starts, in the background and up to its plan, for a play of the live
  page that no agent listens for. An agent that is about to start the live sets itself first:
  `tf agent set claude` (Claude Code), `tf agent set codex` (Codex).
  tf agent      print the agent that is set (claude when none was)
  set <name>    write it to ~/.tf/agent; the name is claude, codex, or one with `<name>.start=`
                and `<name>.resume=` lines in that file. A running live keeps the agent it
                started with: `tf live stop` and `tf live` take the new one. For an agent the
                live itself started (`TF_AGENT` is set) it writes nothing";

/// The agent with no file.
pub const DEFAULT: &str = "claude";

/// The built-in profiles: the name, the line that starts the agent and the line that resumes it.
/// Both were proven by hand: the start runs in the background with no terminal, makes the plan
/// and changes nothing (plan mode; a read-only sandbox).
const PROFILES: [(&str, &str, &str); 2] = [
    (
        "claude",
        "claude -p \"/tf -t {ids}\" --permission-mode plan --session-id {session}",
        "cd {root} && claude --resume {session}",
    ),
    (
        "codex",
        "codex exec --json -s read-only '$tf -t {ids}'",
        "cd {root} && codex resume {session}",
    ),
];

/// An agent the orchestrator can start: its name and its two command lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Agent {
    pub name: String,
    start: String,
    resume: String,
}

/// `$HOME/.tf/agent`.
pub fn file(home: &Path) -> PathBuf {
    home.join(".tf").join("agent")
}

/// The value of the line `key=` of the file.
fn value<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines()
        .find_map(|l| Some(l.strip_prefix(key)?.strip_prefix('=')?.trim()))
        .filter(|v| !v.is_empty())
}

/// The agent named `name`: its lines in `text` win over the built-in profile.
fn named(text: &str, name: &str) -> Result<Agent, String> {
    let built_in = PROFILES.iter().find(|(n, _, _)| *n == name);
    let line = |key: &str, built_in: Option<&str>| {
        value(text, &format!("{name}.{key}"))
            .or(built_in)
            .map(str::to_string)
    };
    let (start, resume) = (
        line("start", built_in.map(|p| p.1)),
        line("resume", built_in.map(|p| p.2)),
    );
    match (start, resume) {
        (Some(start), Some(resume)) => Ok(Agent {
            name: name.to_string(),
            start,
            resume,
        }),
        _ => Err(format!(
            "`{name}` is no agent tf knows: claude, codex, or one with `{name}.start=` and `{name}.resume=` lines in ~/.tf/agent"
        )),
    }
}

/// The agent the text of the file sets; `claude` when it names none.
pub fn parse(text: &str) -> Result<Agent, String> {
    named(text, value(text, "agent").unwrap_or(DEFAULT))
}

/// The agent of `home`: the one of its file, `claude` with no file.
pub fn read(home: &Path) -> Result<Agent, String> {
    let text = std::fs::read_to_string(file(home)).unwrap_or_default();
    parse(&text).map_err(|e| format!("{}: {e}", file(home).display()))
}

/// `s` as one word of a shell line.
fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

fn ids_text(ids: &[u64]) -> String {
    let ids: Vec<String> = ids.iter().map(u64::to_string).collect();
    ids.join(" ")
}

impl Agent {
    /// Whether the orchestrator names the session (a start line with `{session}`); else the agent
    /// does, in its output.
    pub fn takes_a_session(&self) -> bool {
        self.start.contains("{session}")
    }

    /// The shell line that starts the agent on the tasks `ids`; it is run in the home folder of
    /// the project.
    pub fn start_line(&self, root: &Path, ids: &[u64], session: &str) -> String {
        self.start
            .replace("{ids}", &ids_text(ids))
            .replace("{root}", &quote(&root.to_string_lossy()))
            .replace("{session}", session)
    }

    /// The shell line the owner pastes in a terminal to open the session of the agent.
    pub fn resume_line(&self, root: &Path, session: &str) -> String {
        self.resume
            .replace("{root}", &quote(&root.to_string_lossy()))
            .replace("{session}", session)
    }
}

/// The id of the session an agent names in its output: the value of the first `"thread_id"` or
/// `"session_id"` of its JSON lines (Codex says `{"type":"thread.started","thread_id":"..."}`
/// first).
pub fn session_in(output: &str) -> Option<String> {
    output.lines().find_map(|l| {
        ["\"thread_id\"", "\"session_id\""].iter().find_map(|key| {
            let rest = l.split_once(key)?.1.trim_start().strip_prefix(':')?;
            let id = rest.trim_start().strip_prefix('"')?.split('"').next()?;
            let plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
            (!id.is_empty() && id.chars().all(plain)).then(|| id.to_string())
        })
    })
}

/// A UUID (version 4) for a session the orchestrator names: from the random source of the system,
/// else from the time and the process.
pub fn new_session() -> String {
    use std::io::Read;
    let mut b = [0u8; 16];
    let random = std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut b));
    if random.is_err() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let seed = nanos ^ ((std::process::id() as u128) << 64);
        b = seed.to_le_bytes();
    }
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let hex: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    )
}

/// Writes `name` as the agent of `home`, keeping the other lines of the file. Returns the text
/// written.
fn set(home: &Path, name: &str) -> Result<String, String> {
    let path = file(home);
    let old = std::fs::read_to_string(&path).unwrap_or_default();
    named(&old, name)?;
    let mut lines = vec![format!("agent={name}")];
    lines.extend(
        old.lines()
            .filter(|l| !l.starts_with("agent=") && !l.trim().is_empty())
            .map(str::to_string),
    );
    let text = lines.join("\n") + "\n";
    let io = |e: std::io::Error| format!("{}: {e}", path.display());
    std::fs::create_dir_all(home.join(".tf")).map_err(io)?;
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, &text)
        .and_then(|_| std::fs::rename(&tmp, &path))
        .map_err(io)?;
    Ok(text)
}

pub fn run(args: &[String]) -> ExitCode {
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    let Some(home) = index::home() else {
        eprintln!("tf agent: $HOME is not set");
        return ExitCode::FAILURE;
    };
    let result = match a.as_slice() {
        [] => read(&home).map(|agent| println!("{}", agent.name)),
        // an agent the live started is not the one that starts the live: its word changes nothing
        ["set", _] if std::env::var_os("TF_AGENT").is_some() => {
            println!("tf agent: an agent the live started sets no agent, nothing written");
            Ok(())
        }
        ["set", name] => set(&home, name).map(|_| {
            println!("tf agent: {name}");
            // the running server read the file when it started
            if let Some(running) = live::running_agent(&home).filter(|r| r != name) {
                println!(
                    "tf agent: the running live keeps {running}: `tf live stop` and `tf live` take {name}"
                );
            }
        }),
        _ => {
            eprintln!("tf agent: bad arguments\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("tf agent: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::tests::tmp;

    #[test]
    fn the_agent_is_claude_until_another_is_set() {
        let home = tmp("agent-default");
        assert_eq!(read(&home).unwrap().name, "claude");
        set(&home, "codex").unwrap();
        assert_eq!(
            std::fs::read_to_string(file(&home)).unwrap(),
            "agent=codex\n"
        );
        assert_eq!(read(&home).unwrap().name, "codex");
        let e = set(&home, "gpt").unwrap_err();
        assert!(e.starts_with("`gpt` is no agent tf knows"), "{e}");
        assert_eq!(
            read(&home).unwrap().name,
            "codex",
            "a refused name writes nothing"
        );
    }

    #[test]
    fn the_lines_of_the_file_give_another_agent_and_survive_a_set() {
        let home = tmp("agent-custom");
        std::fs::create_dir_all(home.join(".tf")).unwrap();
        let lines = "mine.start=mine plan {ids} --id {session}\nmine.resume=cd {root} && mine open {session}\nclaude.start=claude -p 'tf {ids}'\n";
        std::fs::write(file(&home), lines).unwrap();
        // no `agent=` line: claude, with the start line of the file and its own resume line
        let claude = read(&home).unwrap();
        assert_eq!(claude.start, "claude -p 'tf {ids}'");
        assert_eq!(claude.resume, PROFILES[0].2);
        assert!(!claude.takes_a_session());
        set(&home, "mine").unwrap();
        assert_eq!(
            std::fs::read_to_string(file(&home)).unwrap(),
            format!("agent=mine\n{lines}")
        );
        let mine = read(&home).unwrap();
        assert_eq!(
            mine.start_line(Path::new("/h/a"), &[7, 8], "s-1"),
            "mine plan 7 8 --id s-1"
        );
        // half a profile is no agent
        std::fs::write(file(&home), "agent=half\nhalf.start=x\n").unwrap();
        assert!(read(&home).unwrap_err().contains("`half` is no agent"));
    }

    #[test]
    fn the_profiles_fill_the_ids_the_root_and_the_session() {
        let claude = parse("").unwrap();
        assert!(claude.takes_a_session());
        assert_eq!(
            claude.start_line(Path::new("/h/dev/a"), &[10, 20], "u-1"),
            "claude -p \"/tf -t 10 20\" --permission-mode plan --session-id u-1"
        );
        assert_eq!(
            claude.resume_line(Path::new("/h/my dev/it's"), "u-1"),
            "cd '/h/my dev/it'\\''s' && claude --resume u-1"
        );
        let codex = parse("agent=codex\n").unwrap();
        assert!(!codex.takes_a_session());
        assert_eq!(
            codex.start_line(Path::new("/h/dev/a"), &[10], ""),
            "codex exec --json -s read-only '$tf -t 10'"
        );
        assert_eq!(
            codex.resume_line(Path::new("/h/dev/a"), "t-9"),
            "cd '/h/dev/a' && codex resume t-9"
        );
    }

    #[test]
    fn the_session_of_an_agent_is_read_from_its_output() {
        let out = "warming up\n{\"type\":\"thread.started\",\"thread_id\":\"01a289b3-2780-7700-b535-cbd90fb5b1bb\"}\n{\"type\":\"turn.started\"}\n";
        assert_eq!(
            session_in(out).as_deref(),
            Some("01a289b3-2780-7700-b535-cbd90fb5b1bb")
        );
        assert_eq!(
            session_in("{\"session_id\": \"abc_1\"}").as_deref(),
            Some("abc_1")
        );
        assert_eq!(session_in("{\"thread_id\":\"a b; rm\"}"), None);
        assert_eq!(session_in("no id here"), None);
    }

    #[test]
    fn a_session_the_orchestrator_names_is_a_uuid() {
        let (a, b) = (new_session(), new_session());
        assert_ne!(a, b);
        let parts: Vec<usize> = a.split('-').map(str::len).collect();
        assert_eq!(parts, [8, 4, 4, 4, 12]);
        assert_eq!(a.as_bytes()[14], b'4');
        assert!(a.chars().all(|c| c.is_ascii_hexdigit() || c == '-'));
    }
}
