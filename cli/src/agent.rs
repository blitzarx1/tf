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
//! by spaces), `{root}` (the home folder of the project, quoted for the shell), `{session}`
//! (the id of the session of the agent) and, in the resume line, `{run}` (the number the
//! orchestrator gave the agent it started). A start line with `{session}` gets an id the
//! orchestrator makes (a UUID); an agent that names its own session prints it, and the
//! orchestrator reads it from the output (`session_in`).
//!
//! The resume line sets `TF_AGENT_RUN={run}` for the agent it opens: the `tf session` commands of
//! the resumed session then say which agent of the orchestrator they are (the header `Tf-Run`),
//! and the session they start takes the place of the one the orchestrator registered, whatever
//! its goal. A session resumed without that variable is not known as that agent.
//!
//! The server reads the file once, when it starts: a later `tf agent set` is for the next one.
//!
//! The start line is run by `sh`, with the `PATH` of the login shell of the owner (`shell_path`),
//! not the one of the process that started the server: an agent is found the same from a terminal,
//! from another agent and from an editor that never reads the startup files of the shell.

use crate::index;
use crate::live;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

pub const USAGE: &str = "usage: tf agent
       tf agent set <name>
  The agent the one tf live starts, in the background and up to its plan, for a play of the live
  page that no agent listens for. An agent that is about to start the live sets itself first:
  `tf agent set claude` (Claude Code), `tf agent set codex` (Codex).
  tf agent      print the agent that is set (claude when none was)
  set <name>    write it to ~/.tf/agent; the name is claude, codex, or one with `<name>.start=`
                and `<name>.resume=` lines in that file (`{ids}`, `{root}`, `{session}`; in the
                resume line `TF_AGENT_RUN={run}` makes the resumed session known to the live). A running live keeps the agent it
                started with: `tf live stop` and `tf live` take the new one. For an agent the
                live itself started (`TF_AGENT` is set) it writes nothing
  The live starts the agent with the PATH of your login shell (`$SHELL -l -i`, asked once when the
  server starts), so it finds the agent your terminal finds, wherever `tf live` was run from.";

/// The agent with no file.
pub const DEFAULT: &str = "claude";

/// The built-in profiles: the name, the line that starts the agent and the line that resumes it.
/// Both were proven by hand: the start runs in the background with no terminal, makes the plan
/// and changes nothing (plan mode; a read-only sandbox).
const PROFILES: [(&str, &str, &str); 2] = [
    (
        "claude",
        "claude -p \"/tf -t {ids}\" --permission-mode plan --session-id {session}",
        "cd {root} && TF_AGENT_RUN={run} claude --resume {session}",
    ),
    (
        "codex",
        "codex exec --json -s read-only '$tf -t {ids}'",
        "cd {root} && TF_AGENT_RUN={run} codex resume {session}",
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

    /// The shell line the owner pastes in a terminal to open the session of the agent `run` of
    /// the orchestrator.
    pub fn resume_line(&self, root: &Path, session: &str, run: u64) -> String {
        self.resume
            .replace("{root}", &quote(&root.to_string_lossy()))
            .replace("{session}", session)
            .replace("{run}", &run.to_string())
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

/// The marks around the `PATH` in what the shell says: its startup files may print too.
const PATH_MARKS: (&str, &str) = ("tf-path-begin", "tf-path-end");

/// The `PATH` of the login shell of the owner, as a terminal has it: `shell` is run as an
/// interactive login shell, so that it reads all its startup files, and says its `PATH`. The
/// words of the line read the same in zsh, bash and fish. An error says why there is none.
pub fn shell_path(shell: &Path, timeout: Duration) -> Result<String, String> {
    let line = format!(
        "echo {}; printenv PATH; echo {}",
        PATH_MARKS.0, PATH_MARKS.1
    );
    let mut cmd = Command::new(shell);
    cmd.args(["-l", "-i", "-c", &line]);
    path_said_by(cmd, timeout)
}

/// Runs `cmd` and returns the line it prints between the marks, as soon as it is there. A command
/// that cannot be started, says no such line or is not done within `timeout` (it is killed then)
/// is an error.
fn path_said_by(mut cmd: Command, timeout: Duration) -> Result<String, String> {
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    // no terminal for an interactive shell to take
    live::detach(&mut cmd);
    let mut child = cmd.spawn().map_err(|e| format!("cannot start it: {e}"))?;
    let out = child.stdout.take().expect("the output is piped");
    let (tx, rx) = mpsc::channel();
    // the answer is sent when its last mark is read: a process the startup files left behind may
    // hold the output open long after the shell is done
    thread::spawn(move || {
        let mut path: Option<String> = None;
        let mut marked = false;
        for l in BufReader::new(out).lines() {
            let Ok(l) = l else { break };
            if marked && l == PATH_MARKS.1 {
                let _ = tx.send(path.take());
                return;
            }
            path = (marked && path.is_none()).then_some(l.clone()).or(path);
            marked |= l == PATH_MARKS.0;
        }
        let _ = tx.send(None);
    });
    let said = rx.recv_timeout(timeout);
    let _ = child.kill();
    let _ = child.wait();
    match said {
        Ok(Some(path)) if !path.trim().is_empty() => Ok(path),
        Ok(_) => Err("it printed no PATH".into()),
        Err(_) => Err(format!("no answer in {} s", timeout.as_secs_f32())),
    }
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
            claude.resume_line(Path::new("/h/my dev/it's"), "u-1", 5),
            "cd '/h/my dev/it'\\''s' && TF_AGENT_RUN=5 claude --resume u-1"
        );
        let codex = parse("agent=codex\n").unwrap();
        assert!(!codex.takes_a_session());
        assert_eq!(
            codex.start_line(Path::new("/h/dev/a"), &[10], ""),
            "codex exec --json -s read-only '$tf -t 10'"
        );
        assert_eq!(
            codex.resume_line(Path::new("/h/dev/a"), "t-9", 6),
            "cd '/h/dev/a' && TF_AGENT_RUN=6 codex resume t-9"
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

    /// `sh -c <line>`, for a shell that says what the test wants.
    fn sh(line: &str) -> Command {
        let mut cmd = Command::new("sh");
        cmd.args(["-c", line]);
        cmd
    }

    #[test]
    fn the_path_of_the_shell_is_the_line_between_the_marks() {
        let wait = Duration::from_secs(5);
        // the startup files print before it, and a line after the answer changes nothing
        let said = "echo welcome; echo /not/this; echo tf-path-begin; echo '/x/my bin:/usr/bin'; echo tf-path-end; echo bye";
        assert_eq!(
            path_said_by(sh(said), wait).as_deref(),
            Ok("/x/my bin:/usr/bin")
        );
        // the answer does not wait for what holds the output open after it
        let held = "echo tf-path-begin; echo /x; echo tf-path-end; sleep 2";
        assert_eq!(
            path_said_by(sh(held), Duration::from_secs(1)).as_deref(),
            Ok("/x")
        );
        for none in [
            "echo /usr/bin",
            "echo tf-path-begin; echo; echo tf-path-end",
            "echo tf-path-begin; echo /x",
        ] {
            assert_eq!(
                path_said_by(sh(none), wait).unwrap_err(),
                "it printed no PATH",
                "{none}"
            );
        }
        // a shell that hangs is not waited for, and one that is not there says so
        let e = path_said_by(sh("sleep 2"), Duration::from_millis(100)).unwrap_err();
        assert_eq!(e, "no answer in 0.1 s");
        let e = shell_path(Path::new("/no/such/shell-of-tf"), wait).unwrap_err();
        assert!(e.starts_with("cannot start it: "), "{e}");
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
