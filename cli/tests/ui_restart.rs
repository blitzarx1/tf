//! `tf ui restart` puts a new server in the place of the running one, on the same port, and `tf stop` ends it.
use std::path::PathBuf;
use std::{fs, process::Command};

/// A fake `$HOME` with a `.tf`, whose server is stopped at the end, also when the test fails.
struct Home(PathBuf);

impl Home {
    fn new(name: &str) -> Home {
        let dir = std::env::temp_dir().join(format!("tf-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join(".tf")).unwrap();
        let home = fs::canonicalize(&dir).unwrap();
        fs::write(home.join(".tf/tf.md"), "## [todo] a\n`10`\n").unwrap();
        Home(home)
    }

    fn tf(&self, args: &str) -> (bool, String) {
        let out = Command::new(env!("CARGO_BIN_EXE_tf"))
            .current_dir(&self.0)
            .env("HOME", &self.0)
            .args(args.split_whitespace())
            .output()
            .unwrap();
        (
            out.status.success(),
            String::from_utf8_lossy(&out.stdout).into(),
        )
    }

    /// The port and the pid of the record of the server.
    fn record(&self) -> (String, String) {
        let text = fs::read_to_string(self.0.join(".tf/.ui")).unwrap();
        let of = |key| text.lines().find_map(|l| l.strip_prefix(key)).unwrap();
        (of("port=").into(), of("pid=").into())
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        self.tf("stop --yes");
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_restart_starts_a_new_server_on_the_same_port() {
    let h = Home::new("restart");
    // none runs: it starts one, on a free port
    let (ok, said) = h.tf("ui restart --no-open --port 0");
    assert!(ok, "{said}");
    let (port, pid) = h.record();
    assert!(
        said.contains(&format!("http://127.0.0.1:{port}/")),
        "{said}"
    );
    let (ok, said) = h.tf("ui restart --no-open");
    assert!(ok && said.contains("stopped"), "{said}");
    let (port_now, pid_now) = h.record();
    assert_eq!(port_now, port);
    assert_ne!(pid_now, pid);
}

/// The status and the body of a `POST /stop` as the page sends it.
fn ask_to_stop(port: &str, body: &str) -> (String, String) {
    use std::io::{Read, Write};
    let mut s = std::net::TcpStream::connect(format!("127.0.0.1:{port}")).unwrap();
    let n = body.len();
    write!(
        s,
        "POST /stop HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Length: {n}\r\n\r\n{body}"
    )
    .unwrap();
    let mut said = String::new();
    let _ = s.read_to_string(&mut said);
    let (head, body) = said.split_once("\r\n\r\n").unwrap();
    (head[9..12].into(), body.into())
}

#[test]
fn a_stop_beside_work_needs_a_yes() {
    let h = Home::new("stop");
    assert!(h.tf("stop").1.contains("no server is running"));
    // nothing works: it stops at once
    assert!(h.tf("ui --no-open --port 0").0);
    let (ok, said) = h.tf("stop");
    assert!(ok && said.contains("stopped http"), "{said}");
    assert!(!h.0.join(".tf/.ui").exists());
    // a session runs, and there is no terminal to ask in
    assert!(h.tf("ui --no-open --port 0").0);
    assert!(h.tf("session start 10").1.contains("started"));
    let (ok, said) = h.tf("stop");
    assert!(!ok && said.contains("still working:\n* "), "{said}");
    // the page gets the same lines
    let (port, _) = h.record();
    let (status, work) = ask_to_stop(&port, "");
    assert_eq!(status, "409");
    assert!(said.contains(work.trim()), "{work}");
    assert_eq!(ask_to_stop(&port, "yes").0, "200");
    assert!(h.tf("stop").1.contains("no server is running"));
    // the session is there after the next start, and `--yes` asks nothing
    assert!(h.tf("ui --no-open --port 0").0);
    let (ok, said) = h.tf("stop --yes");
    assert!(
        ok && said.contains("stopped") && !said.contains("still"),
        "{said}"
    );
}
