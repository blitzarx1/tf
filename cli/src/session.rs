//! `tf session start|update|end`: the agent talks to the running `tf live`. A session is the list
//! of tasks of the plan of the agent; the live view marks them and keeps their status. The one
//! server of the machine is found by `$HOME/.tf/.live` (port and pid). Every request carries the
//! home folder of the nearest `.tf` (the `Tf-Root` header): the session is of that project, and the
//! picks and the plays the agent gets are the ones of the tasks that live there. Several sessions
//! run side by side. With no server running the command says nothing and succeeds: a missing live
//! view never blocks the work, and the wait for a play connects again by itself. It sends nothing to `tf.md`.

use crate::index;
use crate::live;
use crate::session_hook;
use crate::tfmd::{self, parser::is_session_id};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::thread;
use std::time::{Duration, Instant};

pub const USAGE: &str = "usage: tf session start <task_id>...
       tf session update <goal_id> <task_id> working|blocked|done
       tf session update <goal_id> --add <task_id>
       tf session end <goal_id>
       tf session picked
       tf session wait [--timeout <secs>]
       tf session hooks [<name>]
  The one tf live of the machine serves every project; a session is of the project the command is
  run in (the nearest .tf), and several sessions run side by side.
  start     hand the tasks to the running tf live; the first is the goal that names the session; the
            agent starts it first, before plan mode (a task that is not written yet joins later)
  picked    print the tasks of this project the owner picked on the live page (multiselect), one
            id per line; nothing with no live view
  wait      wait until the owner presses play on the live page for tasks of this project and print
            their ids on one line: the tasks to pick and plan together (`tf deps` order is yours
            to apply). Add them to your session at once (`update <goal> --add`, or `start`): a
            task of a running session is locked on the page and is not played twice. The
            owner chooses on the page which waiting terminal gets a play, also one that works
            already (the list has the last used first). It waits as long as it
            takes: when the live view stops it connects again by itself, in silence, until one
            runs. With `--timeout` it exits 3 after that many seconds with no play. A background
            command: the agent is told when it exits, so one per agent is enough.
            An agent the live started in the background (`TF_AGENT` is set) takes no play: for
            it the command returns at once
  update    a status of a task of the session, or a task added to it
  end       the session is over
  hooks     list the session hooks for this folder: the small agent calls the live makes by itself when
            the planning of a session starts, when its plan is ready and when its implementation is over.
            A hook is a file `.tf/hook/<name>.md` of the nearest .tf, of one above it or of ~/.tf, or part
            of tf; the nearest file of a name wins, and an empty `on:` switches the hook off. One line
            for each, the nearest first:
            <name><TAB><points><TAB><model><TAB><path, or `built in`><TAB><description>[<TAB>shadowed by <path>]
            With <name> it prints the file of that hook, to copy and change
  With no live view running the other commands print nothing and succeed.";

/// One request to the server: the method, the path and the body.
#[derive(Debug, PartialEq)]
pub(crate) struct Request {
    pub(crate) method: &'static str,
    pub(crate) path: String,
    pub(crate) body: String,
    /// How long the answer may take, in seconds.
    pub(crate) wait: u64,
}

/// What a command asks for: one request, or the wait for a play, with its limit when it has one.
#[derive(Debug, PartialEq)]
enum Cmd {
    Send(Request),
    Wait(Option<Duration>),
    /// The session hooks, or the file of one: no server is asked.
    Hooks(Option<String>),
}

/// The longest wait of one request (the server gives no longer one); the wait asks again.
const ASK: u64 = 600;
/// The pause before the wait connects again to a live view that does not answer.
const PAUSE: Duration = Duration::from_secs(2);

fn id(s: &str) -> Result<u64, String> {
    s.parse().map_err(|_| format!("`{s}` is not a task id"))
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
        ["update", goal, "--add", task] => Ok(Cmd::Send(Request {
            method: "POST",
            path: format!("/session/{}/update", id(goal)?),
            body: format!("add {}", id(task)?),
            wait: 0,
        })),
        ["update", goal, task, status @ ("working" | "blocked" | "done")] => {
            Ok(Cmd::Send(Request {
                method: "POST",
                path: format!("/session/{}/update", id(goal)?),
                body: format!("{} {status}", id(task)?),
                wait: 0,
            }))
        }
        ["wait", rest @ ..] => {
            let limit = match rest {
                [] => None,
                ["--timeout", n] => Some(
                    n.parse::<u64>()
                        .ok()
                        .filter(|n| *n > 0)
                        .ok_or("--timeout is a number of seconds")?,
                ),
                _ => return Err("bad arguments".into()),
            };
            Ok(Cmd::Wait(limit.map(Duration::from_secs)))
        }
        ["hooks"] => Ok(Cmd::Hooks(None)),
        ["hooks", name] => Ok(Cmd::Hooks(Some(name.to_string()))),
        ["picked"] => Ok(Cmd::Send(Request {
            method: "GET",
            path: "/pick".into(),
            body: String::new(),
            wait: 0,
        })),
        ["end", goal] => Ok(Cmd::Send(Request {
            method: "DELETE",
            path: format!("/session/{}", id(goal)?),
            body: String::new(),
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

/// The port of the running server, from `$HOME/.tf/.live`; None when there is no record.
pub(crate) fn port() -> Option<u16> {
    live::recorded_port(&index::home()?)
}

/// Sends the request in the name of the project `root`; Ok(None) when nothing answers on the port.
pub(crate) fn send(port: u16, r: &Request, root: &Path) -> Result<Option<(u16, String)>, String> {
    // the Claude Code session the agent runs in: the live gives its resume command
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

/// Waits for a play of the project `root` and gives its line of ids; None when `limit` is over. A
/// live view that does not run, stops or starts again is no news for the agent: the wait asks
/// `port` where it is and connects again, in silence. An answer that refuses the request (4xx) is
/// an error: to ask again would not change it.
fn wait_for_play(
    port: &dyn Fn() -> Option<u16>,
    root: &Path,
    limit: Option<Duration>,
    pause: Duration,
) -> Result<Option<String>, String> {
    let start = Instant::now();
    loop {
        let left = limit.map(|l| l.saturating_sub(start.elapsed()));
        if left.is_some_and(|l| l.is_zero()) {
            return Ok(None);
        }
        let secs = left.map_or(ASK, |l| (l.as_secs_f64().ceil() as u64).min(ASK));
        let ask = Request {
            method: "GET",
            path: format!("/play?wait={secs}"),
            body: String::new(),
            wait: secs,
        };
        match port().map(|p| send(p, &ask, root)) {
            Some(Ok(Some((200, ids)))) => return Ok(Some(ids)),
            Some(Ok(Some((204, _)))) => {}
            Some(Ok(Some((code @ 400..=499, text)))) => {
                return Err(format!("the live view answered {code}: {text}"))
            }
            _ => thread::sleep(left.map_or(pause, |l| l.min(pause))),
        }
    }
}

/// Ends the process when the one that started it is gone: a play must not go to a wait that
/// nobody reads.
fn end_with_the_parent() {
    let parent = std::os::unix::process::parent_id();
    thread::spawn(move || loop {
        thread::sleep(PAUSE);
        if std::os::unix::process::parent_id() != parent {
            std::process::exit(0);
        }
    });
}

/// What `tf session wait` says to the agent when a play of the tasks `ids` comes. The transcript of
/// the agent is searched for this very line (`played`).
const PLAYED: &str =
    "the owner pressed `plan` on the tf live page for these tasks: work them as `/tf -t ";

fn play_line(ids: &str) -> String {
    format!("{PLAYED}{ids}`")
}

/// The ids of the play when `output` is what `tf session wait` printed for one, and nothing else: the
/// line of the ids, then the line that names them again.
pub fn played(output: &str) -> Option<&str> {
    let (ids, line) = output.trim().split_once('\n')?;
    let ids = ids.trim();
    let all = ids.split(' ').all(|id| id.parse::<u64>().is_ok());
    (all && line.trim() == play_line(ids)).then_some(ids)
}

pub fn run(args: &[String]) -> ExitCode {
    let cmd = match parse(args) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("tf session: {e}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    // An agent the live started in the background works for one play and takes no other. A wait
    // would hold its process long after the work is done.
    if matches!(cmd, Cmd::Wait(_)) && std::env::var_os("TF_AGENT").is_some() {
        eprintln!(
            "tf session wait: an agent the live started takes no other play: the live starts another one for it"
        );
        return ExitCode::SUCCESS;
    }
    if let Cmd::Hooks(name) = &cmd {
        return match session_hook::print(name.as_deref()) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("tf session hooks: {e}");
                ExitCode::FAILURE
            }
        };
    }
    let root = match root() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let req = match cmd {
        Cmd::Send(r) => r,
        Cmd::Hooks(_) => return ExitCode::SUCCESS,
        Cmd::Wait(limit) => {
            end_with_the_parent();
            return match wait_for_play(&port, &root, limit, PAUSE) {
                Ok(Some(ids)) => {
                    print!("{ids}");
                    // a conversation that was cleared meanwhile does not know what it waited for
                    eprintln!("{}", play_line(ids.trim()));
                    ExitCode::SUCCESS
                }
                Ok(None) => ExitCode::from(3),
                Err(e) => {
                    eprintln!("tf session: {e}");
                    ExitCode::FAILURE
                }
            };
        }
    };
    // a missing live view is no news: the work goes on without it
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
                if req.method == "POST" && req.path == "/session" {
                    format!("started {body}")
                } else {
                    "ok".into()
                }
            );
            ExitCode::SUCCESS
        }
        Ok(Some((code, body))) => {
            eprintln!("tf session: the live view answered {code}: {body}");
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
        assert_eq!(p(&["picked"]).unwrap().path, "/pick");
        assert_eq!(cmd(&["wait"]), Ok(Cmd::Wait(None)));
        assert_eq!(
            cmd(&["hooks", "title"]),
            Ok(Cmd::Hooks(Some("title".into())))
        );
        let limit = Some(Duration::from_secs(30));
        assert_eq!(cmd(&["wait", "--timeout", "30"]), Ok(Cmd::Wait(limit)));
        for bad in [
            &["start"][..],
            &["start", "x"],
            &["update", "5", "6", "odd"],
            &["end"],
            &["picked", "5"],
            &["wait", "--timeout"],
            &["wait", "--timeout", "0"],
            &["wait", "5"],
            &["go"],
            &[],
        ] {
            assert!(p(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn the_wait_goes_on_through_a_stop_and_a_restart_of_the_live() {
        use std::net::TcpListener;
        use std::sync::atomic::{AtomicUsize, Ordering};
        let pause = Duration::from_millis(1);
        let bind = || TcpListener::bind(("127.0.0.1", 0)).unwrap();
        // the whole request is read: a close with bytes left is a reset, and the answer is lost
        fn answer(l: &TcpListener, text: &str) {
            let (mut s, _) = l.accept().unwrap();
            let (mut got, mut buf) = (Vec::new(), [0; 1024]);
            while !got.ends_with(b"\r\n\r\n") {
                let n = s.read(&mut buf).unwrap();
                got.extend(&buf[..n]);
            }
            s.write_all(text.as_bytes()).unwrap();
        }
        let of = |l: &TcpListener| Some(l.local_addr().unwrap().port());
        // no server: the wait ends with its limit only
        let limit = Some(Duration::from_millis(30));
        let none = wait_for_play(&|| None, Path::new("/x"), limit, pause);
        assert_eq!(none, Ok(None));
        // one that hangs up, none at all, one on another port with no play yet, and the play
        let (a, b) = (bind(), bind());
        let ports = [of(&a), None, of(&b), of(&b)];
        let server = thread::spawn(move || {
            answer(&a, "");
            answer(&b, "HTTP/1.1 204 No Content\r\n\r\n");
            answer(&b, "HTTP/1.1 200 OK\r\n\r\n7 10\n");
            b
        });
        let asked = AtomicUsize::new(0);
        let port = || ports[asked.fetch_add(1, Ordering::SeqCst)];
        let got = wait_for_play(&port, Path::new("/x"), None, pause);
        assert_eq!(got, Ok(Some("7 10\n".into())));
        // a refusal is an error
        let b = server.join().unwrap();
        let port = of(&b);
        let server = thread::spawn(move || {
            answer(&b, "HTTP/1.1 400 Bad Request\r\n\r\nno");
        });
        assert!(wait_for_play(&|| port, Path::new("/x"), None, pause).is_err());
        server.join().unwrap();
    }

    #[test]
    fn nothing_listening_is_not_an_answer() {
        let l = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = l.local_addr().unwrap().port();
        drop(l);
        let sent = send(port, &p(&["end", "1"]).unwrap(), Path::new("/x"));
        assert_eq!(sent, Ok(None));
    }
}
