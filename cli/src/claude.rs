//! The agent the live orchestrator starts for a play: Claude Code. It is
//! started in the background in plan mode. Its questions and its plan wait on the page (`tf host`,
//! its permission host), and after `start implementation` it goes on with the work, in the auto mode
//! of Claude Code. For a plan the owner saved it is started in that mode at once, with nothing but
//! the plan (`tf -p <session>`). The owner may take its session over in a terminal at any time (`tf
//! resume`): the agent ends then, and the terminal goes on with its work.
//!
//! The start line gets a session id the orchestrator makes (a UUID), so the resume line is known at
//! once. The session `tf resume` opens has `TF_AGENT_RUN` with the number of the run: its `tf
//! session` commands then say which agent of the orchestrator they are (the header `Tf-Run`), and
//! the session they start takes the place of the one the orchestrator registered, whatever its
//! tasks are. A session resumed without that variable is not known as that agent.
//!
//! The start line is run by `sh`, with the `PATH` of the login shell of the owner (`shell_path`),
//! not the one of the process that started the server: `claude` is found the same from a terminal,
//! from another agent and from an editor that never reads the startup files of the shell.

use crate::models::Model;
use crate::{host, live};
use serde_json::json;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

/// What an agent of the orchestrator is started for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Work<'a> {
    /// To plan these tasks: a play.
    Plan(&'a [u64]),
    /// To implement the saved plan of this session: it is approved already, so there is no plan mode.
    Implement(u64),
    /// To go on where it failed, in plan mode when it planned: its conversation has all it needs.
    GoOn { plans: bool },
}

/// The shell line that starts Claude Code for `work` with the model `model`, as the session `session`; it
/// is run in the home folder of the project. `tf` is the program that answers for the owner (`tf host`).
/// With `again` the session is there already, and the agent goes on in it with all it knows. `dirs` are the
/// folders whose skills it would not find by itself (`skills::beyond`).
pub fn start_line(
    work: Work,
    model: &Model,
    session: &str,
    again: bool,
    tf: &Path,
    dirs: &[PathBuf],
) -> String {
    let host = json!({"mcpServers": {"tf": {
        "command": tf.to_string_lossy(),
        "args": ["host", session],
        "timeout": host::LONGEST,
    }}});
    let (command, mode) = match work {
        Work::Plan(ids) => {
            let ids: Vec<String> = ids.iter().map(u64::to_string).collect();
            (format!("/tf -t {}", ids.join(" ")), "plan")
        }
        Work::Implement(session) => (format!("/tf -p {session}"), "auto"),
        Work::GoOn { plans } => ("continue".into(), if plans { "plan" } else { "auto" }),
    };
    let how = if again { "--resume" } else { "--session-id" };
    let dirs = dirs.iter().map(|d| quote(&d.to_string_lossy()));
    let dirs: String = dirs.map(|d| format!(" --add-dir {d}")).collect();
    format!(
        "claude -p \"{command}\" --model {} --permission-mode {mode} {how} {session}{dirs} --mcp-config {} --permission-prompt-tool {}",
        model.id,
        quote(&host.to_string()),
        host::TOOL,
    )
}

/// What an agent that answers in an ended session is told beside its conversation: where it is, and what becomes
/// of new work.
const TALK: &str = "The owner writes to you on the live page of tf, in a session that has ended. Answer in this turn. There is no plan mode and no question tool: what you need to know you ask in your answer. A small thing the owner asks for you do at once, as in a terminal. Work that needs a plan, and a bug that comes up, you write as a draft: `tf new <title> -d -` without --agent, in the words of the owner; tf attaches it to this session, and the owner starts its planning on the page. Run no `tf session` and no `tf plan` command: the session stays ended.";

/// The shell line that has Claude Code answer the owner in the conversation `session`, which ended; the words
/// come on its standard input.
pub fn talk_line(model: &Model, session: &str, dirs: &[PathBuf]) -> String {
    let dirs = dirs.iter().map(|d| quote(&d.to_string_lossy()));
    let dirs: String = dirs.map(|d| format!(" --add-dir {d}")).collect();
    format!(
        "claude -p --model {} --permission-mode auto --resume {session}{dirs} --disallowedTools AskUserQuestion,EnterPlanMode,ExitPlanMode --append-system-prompt {}",
        model.id,
        quote(TALK),
    )
}

/// `s` as one word of a shell line.
fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// The shell line the owner pastes in a terminal to open the session `session` of Claude Code
/// there; `tf resume` ends the agent the live runs on it first, so that it is never open twice.
pub fn resume_line(session: &str) -> String {
    format!("tf resume {session}")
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

#[cfg(test)]
mod tests {
    use super::*;

    /// `sh -c <line>`, for a shell that says what the test wants.
    fn sh(line: &str) -> Command {
        let mut cmd = Command::new("sh");
        cmd.args(["-c", line]);
        cmd
    }

    #[test]
    fn a_talk_has_no_plan_mode_and_no_words_in_its_line() {
        let line = talk_line(crate::models::DEFAULT, "s", &[PathBuf::from("/my work")]);
        let m = crate::models::DEFAULT.id;
        let start = format!("claude -p --model {m} --permission-mode auto --resume s --add-dir '/my work' --disallowedTools AskUserQuestion,EnterPlanMode,ExitPlanMode ");
        assert!(line.starts_with(&start), "{line}");
        assert!(line.ends_with(&quote(TALK)), "{line}");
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
    fn the_start_line_names_the_model_also_when_the_session_goes_on() {
        for m in &crate::models::ALL {
            let new = start_line(Work::Plan(&[1, 2]), m, "s", false, Path::new("/tf"), &[]);
            let start = format!(
                "claude -p \"/tf -t 1 2\" --model {} --permission-mode plan --session-id s ",
                m.id
            );
            assert!(new.starts_with(&start), "{new}");
            let on = start_line(
                Work::Implement(1),
                m,
                "s",
                true,
                Path::new("/tf"),
                &["/my work".into()],
            );
            for (plans, mode) in [(true, "plan"), (false, "auto")] {
                let work = Work::GoOn { plans };
                let on = start_line(work, m, "s", true, Path::new("/tf"), &[]);
                let start = format!(
                    "claude -p \"continue\" --model {} --permission-mode {mode} --resume s ",
                    m.id
                );
                assert!(on.starts_with(&start), "{on}");
            }
            assert!(on.contains(" --add-dir '/my work' --mcp-config "), "{on}");
            assert!(on.contains(&format!("--model {} ", m.id)) && on.contains("--resume s "));
        }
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
