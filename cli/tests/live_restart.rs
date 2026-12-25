//! `tf live restart` puts a new server in the place of the running one, on the same port.
use std::path::PathBuf;
use std::{fs, process::Command};

/// A fake `$HOME` with a `.tf`, whose live is stopped at the end, also when the test fails.
struct Home(PathBuf);

impl Home {
    fn new() -> Home {
        let dir = std::env::temp_dir().join(format!("tf-restart-{}", std::process::id()));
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
        let text = fs::read_to_string(self.0.join(".tf/.live")).unwrap();
        let of = |key| text.lines().find_map(|l| l.strip_prefix(key)).unwrap();
        (of("port=").into(), of("pid=").into())
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        self.tf("live stop");
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_restart_starts_a_new_server_on_the_same_port() {
    let h = Home::new();
    // none runs: it starts one, on a free port
    let (ok, said) = h.tf("live restart --no-open --port 0");
    assert!(ok, "{said}");
    let (port, pid) = h.record();
    assert!(
        said.contains(&format!("http://127.0.0.1:{port}/")),
        "{said}"
    );
    let (ok, said) = h.tf("live restart --no-open");
    assert!(ok && said.contains("stopped"), "{said}");
    let (port_now, pid_now) = h.record();
    assert_eq!(port_now, port);
    assert_ne!(pid_now, pid);
}
