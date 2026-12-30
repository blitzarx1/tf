//! `tf resume <session>`: opens a Claude Code session in this terminal, and sees to it that nobody
//! else works on it. Two processes on one session write one transcript and do not see each other's
//! work, so an agent the live runs in the background is ended first (`POST /resume`): the terminal
//! takes the work over, in the mode the agent was in, and goes on with it.

use crate::index;
use crate::session::{self, Request};
use crate::tfmd::parser::is_session_id;
use crate::{skills, transcript};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::thread;
use std::time::Duration;

pub const USAGE: &str = "usage: tf resume <session>
  Opens the Claude Code session <session> (a UUID) in this terminal, in the folder it was started
  in; the live page copies this line at a click on the id of a session. One session has one agent:
  when the live runs it in the background, that agent is ended first, and the terminal goes on with
  its work, in the same mode (the step it was in is done again). A session that is open in another
  terminal is not opened a second time; one of `claude --bg` is attached to";

/// What the live says of a session it hands over to a terminal.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Handed {
    /// The home folder the session works in.
    pub root: PathBuf,
    /// The agent the live started for it, if it did.
    pub run: Option<u64>,
    /// The mode its work goes on in, when it was cut.
    pub mode: Option<String>,
    /// The live lost sight of the agent when it stopped: its process may still run.
    pub lost: bool,
}

impl Handed {
    pub fn encode(&self) -> String {
        let mut out = format!("root {}\n", self.root.display());
        if let Some(n) = self.run {
            out.push_str(&format!("run {n}\n"));
        }
        if let Some(mode) = &self.mode {
            out.push_str(&format!("mode {mode}\n"));
        }
        if self.lost {
            out.push_str("lost\n");
        }
        out
    }

    pub fn decode(text: &str) -> Handed {
        let mut h = Handed::default();
        for line in text.lines() {
            match line.split_once(' ').unwrap_or((line, "")) {
                ("root", p) => h.root = p.into(),
                ("run", n) => h.run = n.parse().ok(),
                ("mode", mode) => h.mode = Some(mode.into()),
                ("lost", _) => h.lost = true,
                _ => {}
            }
        }
        h
    }
}

/// A process that has the session open, as `claude agents --json` lists it.
#[derive(Debug, PartialEq, Eq)]
enum Open {
    /// `claude --bg`: the short id `claude attach` takes.
    Background(String),
    /// Any other one: its pid.
    Process(u64),
}

/// Who has the session open, from the output of `claude agents --json`.
fn open_in(list: &str, session: &str) -> Option<Open> {
    let list: Value = serde_json::from_str(list).ok()?;
    let mut all = list.as_array()?.iter();
    let of = all.find(|a| a["sessionId"] == session && a["pid"].is_u64())?;
    match (of["kind"].as_str(), of["id"].as_str()) {
        (Some("background"), Some(id)) => Some(Open::Background(id.into())),
        _ => Some(Open::Process(of["pid"].as_u64()?)),
    }
}

/// Whether Claude Code has the session open somewhere, asked with the `PATH` `path` of the live.
pub fn is_open(session: &str, path: Option<&str>) -> bool {
    let mut cmd = Command::new("claude");
    crate::live::clean_env(&mut cmd, path);
    asked(cmd, session).is_some()
}

fn who_has(session: &str) -> Option<Open> {
    asked(Command::new("claude"), session)
}

fn asked(mut cmd: Command, session: &str) -> Option<Open> {
    cmd.args(["agents", "--json"])
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    let out = cmd.output().ok()?;
    open_in(&String::from_utf8_lossy(&out.stdout), session)
}

/// Whether the process has a terminal; an agent in the background has none.
fn has_terminal(pid: u64) -> bool {
    let out = Command::new("ps")
        .args(["-o", "tty=", "-p", &pid.to_string()])
        .output();
    out.is_ok_and(|o| {
        let tty = String::from_utf8_lossy(&o.stdout).trim().to_string();
        !tty.is_empty() && !tty.starts_with('?')
    })
}

/// What Claude Code is started with to go on with the session; `dirs` as in `claude::start_line`.
fn arguments(session: &str, cut: Option<&str>, dirs: &[PathBuf]) -> Vec<String> {
    let dirs = dirs.iter().map(|d| d.to_string_lossy().into_owned());
    let mut args: Vec<String> = dirs.flat_map(|d| ["--add-dir".to_string(), d]).collect();
    args.extend(["--resume".to_string(), session.to_string()]);
    if let Some(mode) = cut {
        args.extend(["--permission-mode", mode, "continue"].map(String::from));
    }
    args
}

/// Has the live end its agent on the session; None when no live runs or it does not know it.
fn hand_over(session: &str) -> Result<Option<Handed>, String> {
    let Some(port) = session::port() else {
        return Ok(None);
    };
    let request = Request {
        method: "POST",
        path: "/resume".into(),
        body: session.into(),
        wait: crate::live::HAND_OVER.as_secs(),
    };
    match session::send_as(port, &request, Path::new("/"), None)? {
        Some((200, text)) => Ok(Some(Handed::decode(&text))),
        Some((409, why)) => Err(why),
        _ => Ok(None),
    }
}

/// Puts `cmd` in the place of this process; returns only when it cannot be started.
fn become_it(mut cmd: Command) -> String {
    use std::os::unix::process::CommandExt;
    let e = cmd.exec();
    format!("cannot start `claude`: {e}")
}

fn open(session: &str) -> Result<(), String> {
    let mut handed = hand_over(session)?.unwrap_or_default();
    let mut open = who_has(session);
    // the live started it and lost sight of it: it is ended here, when it still runs
    if handed.lost {
        let agent = match open {
            Some(Open::Process(pid)) => Some(pid).filter(|p| !has_terminal(*p)),
            _ => None,
        };
        if let Some(pid) = agent {
            let _ = Command::new("kill").arg(pid.to_string()).status();
            for _ in 0..100 {
                open = who_has(session);
                if open.is_none() {
                    break;
                }
                thread::sleep(Duration::from_millis(100));
            }
        } else {
            handed.mode = None;
        }
    }
    match open {
        Some(Open::Background(id)) => {
            let mut cmd = Command::new("claude");
            cmd.args(["attach", &id]);
            return Err(become_it(cmd));
        }
        Some(Open::Process(pid)) => {
            return Err(format!(
                "the session is open already, in the process {pid}: go on there, or close it first"
            ));
        }
        None => {}
    }
    let home = index::home().ok_or("$HOME is not set")?;
    let folder = transcript::folder(&home, session)
        .or_else(|| Some(handed.root.clone()).filter(|r| r.is_dir()))
        .ok_or("Claude Code has no transcript of this session on this machine")?;
    let dirs = skills::beyond(&folder, Some(&home), &index::read(&home));
    let mut cmd = Command::new("claude");
    cmd.args(arguments(session, handed.mode.as_deref(), &dirs))
        .current_dir(folder)
        .env_remove("TF_AGENT")
        .env_remove("TF_AGENT_RUN");
    // the live knows the resumed session by it as the agent it started
    if let Some(n) = handed.run {
        cmd.env("TF_AGENT_RUN", n.to_string());
    }
    Err(become_it(cmd))
}

pub fn run(args: &[String]) -> ExitCode {
    let [session] = args else {
        eprintln!("tf resume: bad arguments\n{USAGE}");
        return ExitCode::from(2);
    };
    if !is_session_id(session) {
        eprintln!("tf resume: `{session}` is not the id of a session\n{USAGE}");
        return ExitCode::from(2);
    }
    match open(session) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("tf resume: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "d746a8bc-01a1-4548-94b5-e74de1e25e00";

    #[test]
    fn what_the_live_hands_over_is_read_as_it_was_written() {
        let all = Handed {
            root: "/h/my dev".into(),
            run: Some(7),
            mode: Some("auto".into()),
            lost: true,
        };
        assert_eq!(Handed::decode(&all.encode()), all);
        let bare = Handed {
            root: "/h".into(),
            ..Handed::default()
        };
        assert_eq!(Handed::decode(&bare.encode()), bare);
    }

    #[test]
    fn work_that_was_cut_goes_on_in_its_mode_and_an_ended_session_just_opens() {
        assert_eq!(arguments(ID, None, &[]), ["--resume", ID]);
        let cut = arguments(ID, Some("plan"), &[]);
        assert_eq!(cut[2..], ["--permission-mode", "plan", "continue"]);
        let with = arguments(ID, None, &["/w".into()]);
        assert_eq!(with, ["--add-dir", "/w", "--resume", ID]);
    }

    #[test]
    fn a_session_is_open_only_in_a_process_that_runs() {
        let list = format!(
            r#"[{{"sessionId":"other","pid":1,"kind":"interactive"}},
                {{"sessionId":"{ID}","pid":2,"kind":"KIND","id":"d746a8bc"}}]"#
        );
        let of = |kind: &str| open_in(&list.replace("KIND", kind), ID);
        assert_eq!(of("interactive"), Some(Open::Process(2)));
        assert_eq!(of("background"), Some(Open::Background("d746a8bc".into())));
        let ended = format!(r#"[{{"sessionId":"{ID}","kind":"background","id":"d746a8bc"}}]"#);
        assert_eq!(open_in(&ended, ID), None);
        assert_eq!(open_in("not json", ID), None);
    }
}
