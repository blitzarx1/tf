//! `tf session start|update|end`: the agent talks to the running `tf ui`. A session is the list
//! of tasks of the plan of the agent; the ui marks them and keeps their status. The one
//! server of the machine is found by `$HOME/.tf/.ui` (port and pid). Every request carries the
//! home folder of the nearest `.tf` (the `Tf-Root` header): the session is of that project, and the
//! picks the agent gets are the ones of the tasks that live there. Several sessions
//! run side by side. With no server running the command says nothing and succeeds: a missing ui
//! view never blocks the work. It sends nothing to `tf.md`.

use crate::index;
use crate::session_hook;
use crate::tfmd::{self, parser::is_session_id};
use crate::ui;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

pub const USAGE: &str = "usage: tf session start <task_id>...
       tf session update <session> <task_id> working|blocked|done
       tf session update <session> --add <task_id>
       tf session step <session> <n>
       tf session finalize <session>
       tf session end <session> [--left <why>]
       tf session continue|restart <session>
       tf session picked
       tf session hooks [<name>]
  The one tf ui of the machine serves every project; a session is of the project the command is
  run in (the nearest .tf), and several sessions run side by side.
  <session> is the number `start` prints, or `-`: the running session of the Claude Code conversation the
  command runs in. An agent writes `-`.
  start     hand the tasks to the running tf ui; the agent starts it first, before plan mode (a task that
            is not written yet joins later)
  picked    print the tasks of this project the owner picked on the page (multiselect), one
            id per line; nothing with no ui
            Your session goes on when it has one of the tasks, and `started <session>` names it. The ui
            refuses a task of another running session, and one that is no blocker of the tasks of this one
            and was not written by its plan: the reason is printed, and nothing changes. When another agent
            took the tasks over, what an older one sends is refused too
  update    a status of a task of the session, or a task added to it (the same tasks are refused)
  step      the step <n> of the approved plan is worked now (the numbered list under `## Steps`, the
            first is 1): the ones before it are done
  finalize  the work is done and verified, and the agent does the end the owner chose in the planning:
            the page shows the stage `finalize`. A task that is worked again takes it back
  end       the session is over; the owner goes on with its open tasks on the page. A session with a saved plan
            that promised `Queue: yes` is refused while a repository of its tasks is not on its default
            branch or has uncommitted changes outside .tf: the next plan of the queue starts there.
            --left ends it all the same, and says why: for changes that were there before the work
  continue  the agent of a session that failed goes on in its conversation, in the background
  restart   a fresh agent begins the work of a session that failed again: with its approved plan
            (`tf -p`), else by planning its open tasks (`tf -t`). Both print why when they are refused
  hooks     list the session hooks for this folder: the small agent calls the ui makes by itself when
            the planning of a session starts, when its plan is ready and when its implementation is over.
            A hook is a file `.tf/hook/<name>.md` of the nearest .tf, of one above it or of ~/.tf, or part
            of tf; the nearest file of a name wins, and an empty `on:` switches the hook off. One line
            for each, the nearest first:
            <name><TAB><points><TAB><model><TAB><path, or `built in`><TAB><description>[<TAB>shadowed by <path>]
            With <name> it prints the file of that hook, to copy and change
  With no ui running the commands for it print nothing and succeed.";

/// One request to the server: the method, the path and the body.
#[derive(Debug, PartialEq)]
pub(crate) struct Request {
    pub(crate) method: &'static str,
    pub(crate) path: String,
    pub(crate) body: String,
    /// How long the answer may take, in seconds.
    pub(crate) wait: u64,
}

/// What a command asks for.
#[derive(Debug, PartialEq)]
enum Cmd {
    Send(Request),
    /// The session hooks, or the file of one: no server is asked.
    Hooks(Option<String>),
}

fn id(s: &str) -> Result<u64, String> {
    s.parse().map_err(|_| format!("`{s}` is not a task id"))
}

/// A session as it goes into the path: its id, or `-` for the one of the conversation the command runs in.
pub(crate) fn named(s: &str) -> Result<String, String> {
    match s.parse::<u64>() {
        Ok(id) => Ok(id.to_string()),
        Err(_) if s == "-" => Ok(s.into()),
        Err(_) => Err(format!(
            "`{s}` is not a session: its number, or `-` for your own"
        )),
    }
}

/// The number of a session, for a command about one that does not run: `-` names none.
fn number(s: &str) -> Result<u64, String> {
    s.parse()
        .map_err(|_| format!("`{s}` is not the number of a session"))
}

fn parse(args: &[String]) -> Result<Cmd, String> {
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    match a.as_slice() {
        ["start", ids @ ..] if !ids.is_empty() => {
            let ids: Result<Vec<u64>, _> = ids.iter().map(|s| id(s)).collect();
            let ids: Vec<String> = ids?.iter().map(u64::to_string).collect();
            Ok(Cmd::Send(Request {
                method: "POST",
                path: "/session".into(),
                body: ids.join(" "),
                wait: 0,
            }))
        }
        ["update", session, "--add", task] => Ok(Cmd::Send(Request {
            method: "POST",
            path: format!("/session/{}/update", named(session)?),
            body: format!("add {}", id(task)?),
            wait: 0,
        })),
        ["update", session, task, status @ ("working" | "blocked" | "done")] => {
            Ok(Cmd::Send(Request {
                method: "POST",
                path: format!("/session/{}/update", named(session)?),
                body: format!("{} {status}", id(task)?),
                wait: 0,
            }))
        }
        ["step", session, n] => Ok(Cmd::Send(Request {
            method: "POST",
            path: format!("/session/{}/step", named(session)?),
            body: n
                .parse::<usize>()
                .map_err(|_| format!("`{n}` is not the number of a step"))?
                .to_string(),
            wait: 0,
        })),
        ["finalize", session] => Ok(Cmd::Send(Request {
            method: "POST",
            path: format!("/session/{}/finalize", named(session)?),
            body: String::new(),
            wait: 0,
        })),
        [what @ ("continue" | "restart"), session] => Ok(Cmd::Send(Request {
            method: "POST",
            path: format!("/session/{}/{what}", number(session)?),
            body: String::new(),
            // Claude Code is asked whether a terminal has the conversation open
            wait: 30,
        })),
        ["hooks"] => Ok(Cmd::Hooks(None)),
        ["hooks", name] => Ok(Cmd::Hooks(Some(name.to_string()))),
        ["picked"] => Ok(Cmd::Send(Request {
            method: "GET",
            path: "/pick".into(),
            body: String::new(),
            wait: 0,
        })),
        ["end", session] => Ok(Cmd::Send(Request {
            method: "DELETE",
            path: format!("/session/{}", named(session)?),
            body: String::new(),
            wait: 0,
        })),
        ["end", session, "--left", why] if !why.trim().is_empty() => Ok(Cmd::Send(Request {
            method: "DELETE",
            path: format!("/session/{}", named(session)?),
            body: format!("left {}", why.trim()),
            wait: 0,
        })),
        _ => Err("bad arguments".into()),
    }
}

/// The home folder of the nearest `.tf`: the project this agent works in.
pub(crate) fn root() -> Result<PathBuf, String> {
    let cwd = std::env::current_dir().map_err(|e| format!("tf session: {e}"))?;
    let path = tfmd::find_tf_md(&cwd).map_err(|e| format!("tf session: {e}"))?;
    let root = path.parent().and_then(Path::parent);
    Ok(root.unwrap_or(Path::new("/")).to_path_buf())
}

/// The port of the running server, from `$HOME/.tf/.ui`; None when there is no record.
pub(crate) fn port() -> Option<u16> {
    ui::recorded_port(&index::home()?)
}

/// Sends the request in the name of the project `root`; Ok(None) when nothing answers on the port.
pub(crate) fn send(port: u16, r: &Request, root: &Path) -> Result<Option<(u16, String)>, String> {
    // the Claude Code session the agent runs in: the ui gives its resume command
    let claude = std::env::var("CLAUDE_CODE_SESSION_ID").ok();
    send_as(port, r, root, claude.as_deref())
}

/// `send`, in the name of the Claude Code session `claude`.
pub(crate) fn send_as(
    port: u16,
    r: &Request,
    root: &Path,
    claude: Option<&str>,
) -> Result<Option<(u16, String)>, String> {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let Ok(mut s) = TcpStream::connect_timeout(&addr, Duration::from_secs(2)) else {
        return Ok(None);
    };
    let _ = s.set_read_timeout(Some(Duration::from_secs(5 + r.wait)));
    // an agent the server started says which one it is: its session takes the place of the one
    // the server registered for it
    let run = std::env::var("TF_AGENT_RUN")
        .ok()
        .and_then(|n| n.parse::<u64>().ok())
        .map_or(String::new(), |n| format!("Tf-Run: {n}\r\n"));
    let claude = claude
        .filter(|s| is_session_id(s))
        .map_or(String::new(), |s| format!("Tf-Claude: {s}\r\n"));
    write!(
        s,
        "{} {} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nTf-Root: {}\r\n{run}{claude}Content-Length: {}\r\nConnection: close\r\n\r\n{}",
        r.method,
        r.path,
        root.display(),
        r.body.len(),
        r.body
    )
    .map_err(|e| format!("tf session: {e}"))?;
    let mut out = String::new();
    s.read_to_string(&mut out)
        .map_err(|e| format!("tf session: {e}"))?;
    let status = out
        .split_whitespace()
        .nth(1)
        .and_then(|c| c.parse().ok())
        .unwrap_or(0);
    let body = out
        .split_once("\r\n\r\n")
        .map_or("", |(_, b)| b)
        .to_string();
    Ok(Some((status, body)))
}

/// Tells the ui of the tasks `ids` that were written just now, when Claude Code wrote them: one it talks about
/// with the owner after the end of its session is attached to that session. Returns the id of the session.
pub(crate) fn attach(ids: &str) -> Option<String> {
    std::env::var_os("CLAUDE_CODE_SESSION_ID")?;
    let request = Request {
        method: "POST",
        path: "/session/attach".into(),
        body: ids.into(),
        wait: 0,
    };
    match send(port()?, &request, &root().ok()?).ok()?? {
        (200, session) if !session.is_empty() => Some(session),
        _ => None,
    }
}

pub fn run(args: &[String]) -> ExitCode {
    let cmd = match parse(args) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("tf session: {e}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let req = match cmd {
        Cmd::Send(r) => r,
        Cmd::Hooks(name) => {
            return match session_hook::print(name.as_deref()) {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("tf session hooks: {e}");
                    ExitCode::FAILURE
                }
            }
        }
    };
    let root = match root() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    // a missing ui is no news: the work goes on without it
    let Some(port) = port() else {
        return ExitCode::SUCCESS;
    };
    match send(port, &req, &root) {
        Ok(None) => ExitCode::SUCCESS,
        Ok(Some((200, body))) => {
            if req.path == "/pick" {
                print!("{body}");
                return ExitCode::SUCCESS;
            }
            println!(
                "tf session: {}",
                match req.path.rsplit('/').next() {
                    Some("session") if req.method == "POST" => format!("started {body}"),
                    Some("continue" | "restart") => body.trim().to_string(),
                    _ => "ok".into(),
                }
            );
            ExitCode::SUCCESS
        }
        // a task the session does not take: the reason is for the owner
        Ok(Some((409, body))) => {
            eprintln!("tf session: refused: {body}");
            ExitCode::FAILURE
        }
        Ok(Some((code, body))) => {
            eprintln!("tf session: the ui answered {code}: {body}");
            ExitCode::FAILURE
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cmd(v: &[&str]) -> Result<Cmd, String> {
        parse(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }

    fn p(v: &[&str]) -> Result<Request, String> {
        match cmd(v)? {
            Cmd::Send(r) => Ok(r),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn the_arguments_become_requests() {
        assert_eq!(
            p(&["start", "5", "6"]).unwrap(),
            Request {
                method: "POST",
                path: "/session".into(),
                body: "5 6".into(),
                wait: 0
            }
        );
        assert_eq!(p(&["update", "5", "6", "done"]).unwrap().body, "6 done");
        assert_eq!(p(&["update", "5", "--add", "9"]).unwrap().body, "add 9");
        assert_eq!(p(&["end", "5"]).unwrap().method, "DELETE");
        let left = p(&["end", "-", "--left", "not mine"]).unwrap();
        assert_eq!((left.method, &*left.body), ("DELETE", "left not mine"));
        assert!(p(&["end", "-", "--left"]).is_err() && p(&["end", "-", "--left", " "]).is_err());
        for (args, path) in [
            (&["update", "-", "6", "done"][..], "/session/-/update"),
            (&["update", "-", "--add", "6"], "/session/-/update"),
            (&["step", "-", "2"], "/session/-/step"),
            (&["finalize", "-"], "/session/-/finalize"),
            (&["end", "-"], "/session/-"),
        ] {
            assert_eq!(p(args).unwrap().path, path);
        }
        assert_eq!(p(&["finalize", "5"]).unwrap().path, "/session/5/finalize");
        assert_eq!(p(&["restart", "5"]).unwrap().path, "/session/5/restart");
        assert_eq!(p(&["picked"]).unwrap().path, "/pick");
        assert_eq!(
            cmd(&["hooks", "title"]),
            Ok(Cmd::Hooks(Some("title".into())))
        );
        for bad in [
            &["start"][..],
            &["start", "x"],
            &["update", "5", "6", "odd"],
            &["end"],
            &["end", "x"],
            &["restart", "-"],
            &["finalize"],
            &["picked", "5"],
            &["continue"],
            &["restart", "x"],
            &["wait"],
            &["go"],
            &[],
        ] {
            assert!(p(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn nothing_listening_is_not_an_answer() {
        // a low port: a free one that was let go may be taken by a test that runs beside this one
        let sent = send(1, &p(&["end", "1"]).unwrap(), Path::new("/x"));
        assert_eq!(sent, Ok(None));
    }
}
