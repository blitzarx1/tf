//! `tf session start|update|end`: the agent talks to the running `tf live`. A session is the list of
//! tasks of the plan of the agent; the live view marks them, keeps their status and lets an unmerged
//! blocker not block them. The server is found by `.tf/.live` (port and pid), next to the `tf.md`
//! of the nearest `.tf`. With no server running the command says so and succeeds: a missing live
//! view never blocks the work. It sends nothing to `tf.md`.

use crate::tfmd;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::process::ExitCode;
use std::time::Duration;

pub const USAGE: &str = "usage: tf session start <task_id>...
       tf session update <goal_id> <task_id> working|blocked|done
       tf session update <goal_id> --add <task_id>
       tf session end <goal_id>
  start     hand the tasks of the plan to the running tf live; the first is the goal that names the
            session; the agent starts it after the plan is approved, never in plan mode
  update    a status of a task of the session, or a task added to it
  end       the session is over
  With no live view running the command says so and succeeds.";

/// One request to the server: the method, the path and the body.
#[derive(Debug, PartialEq)]
struct Request {
    method: &'static str,
    path: String,
    body: String,
}

fn id(s: &str) -> Result<u64, String> {
    s.parse().map_err(|_| format!("`{s}` is not a task id"))
}

fn parse(args: &[String]) -> Result<Request, String> {
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    match a.as_slice() {
        ["start", ids @ ..] if !ids.is_empty() => {
            let ids: Result<Vec<u64>, _> = ids.iter().map(|s| id(s)).collect();
            let ids: Vec<String> = ids?.iter().map(u64::to_string).collect();
            Ok(Request {
                method: "POST",
                path: "/session".into(),
                body: ids.join(" "),
            })
        }
        ["update", goal, "--add", task] => Ok(Request {
            method: "POST",
            path: format!("/session/{}/update", id(goal)?),
            body: format!("add {}", id(task)?),
        }),
        ["update", goal, task, status @ ("working" | "blocked" | "done")] => Ok(Request {
            method: "POST",
            path: format!("/session/{}/update", id(goal)?),
            body: format!("{} {status}", id(task)?),
        }),
        ["end", goal] => Ok(Request {
            method: "DELETE",
            path: format!("/session/{}", id(goal)?),
            body: String::new(),
        }),
        _ => Err("bad arguments".into()),
    }
}

/// The port of the running server, from `.tf/.live`; None when there is no such file.
fn port() -> Result<Option<u16>, String> {
    let cwd = std::env::current_dir().map_err(|e| format!("tf session: {e}"))?;
    let path = tfmd::find_tf_md(&cwd).ok_or("tf session: no .tf/tf.md found")?;
    let Ok(text) = std::fs::read_to_string(path.with_file_name(".live")) else {
        return Ok(None);
    };
    Ok(text
        .lines()
        .find_map(|l| l.strip_prefix("port=")?.trim().parse().ok()))
}

/// Sends the request; Ok(None) when nothing answers on the port.
fn send(port: u16, r: &Request) -> Result<Option<(u16, String)>, String> {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let Ok(mut s) = TcpStream::connect_timeout(&addr, Duration::from_secs(2)) else {
        return Ok(None);
    };
    let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
    write!(
        s,
        "{} {} HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        r.method,
        r.path,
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

pub fn run(args: &[String]) -> ExitCode {
    let req = match parse(args) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("tf session: {e}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let none = || {
        println!("tf session: no live view is running, nothing sent");
        ExitCode::SUCCESS
    };
    let port = match port() {
        Ok(Some(p)) => p,
        Ok(None) => return none(),
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    match send(port, &req) {
        Ok(None) => none(),
        Ok(Some((200, body))) => {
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

    fn p(v: &[&str]) -> Result<Request, String> {
        parse(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn the_arguments_become_requests() {
        assert_eq!(
            p(&["start", "5", "6"]).unwrap(),
            Request {
                method: "POST",
                path: "/session".into(),
                body: "5 6".into()
            }
        );
        assert_eq!(p(&["update", "5", "6", "done"]).unwrap().body, "6 done");
        assert_eq!(p(&["update", "5", "--add", "9"]).unwrap().body, "add 9");
        assert_eq!(p(&["end", "5"]).unwrap().method, "DELETE");
        for bad in [
            &["start"][..],
            &["start", "x"],
            &["update", "5", "6", "odd"],
            &["end"],
            &["go"],
            &[],
        ] {
            assert!(p(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn nothing_listening_is_not_an_answer() {
        let l = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = l.local_addr().unwrap().port();
        drop(l);
        assert_eq!(send(port, &p(&["end", "1"]).unwrap()), Ok(None));
    }
}
