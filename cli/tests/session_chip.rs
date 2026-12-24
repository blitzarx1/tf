//! `tf done` writes the id of the Claude Code session it runs in as the session chip of the task.
use std::path::PathBuf;
use std::{fs, process::Command};

const SESSION: &str = "d746a8bc-01a1-4548-94b5-e74de1e25e00";

/// A fake `$HOME` that is its own `.tf`, with one open task.
struct Home(PathBuf);

impl Home {
    fn new(name: &str) -> Home {
        let dir = std::env::temp_dir().join(format!("tf-chip-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join(".tf")).unwrap();
        let home = fs::canonicalize(&dir).unwrap();
        fs::write(home.join(".tf/tf.md"), "## [todo] a\n`10` `x`\n\nBody.\n").unwrap();
        Home(home)
    }

    /// Runs `tf <args>` with the session variable set to `session`, or removed.
    fn run(&self, args: &str, session: Option<&str>) -> String {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_tf"));
        cmd.current_dir(&self.0).env("HOME", &self.0);
        match session {
            Some(s) => cmd.env("CLAUDE_CODE_SESSION_ID", s),
            None => cmd.env_remove("CLAUDE_CODE_SESSION_ID"),
        };
        let out = cmd.args(args.split_whitespace()).output().unwrap();
        assert!(out.status.success(), "{args}: {out:?}");
        String::from_utf8(out.stdout).unwrap()
    }

    fn file(&self) -> String {
        fs::read_to_string(self.0.join(".tf/tf.md")).unwrap()
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn done_in_claude_writes_the_session_and_reopening_takes_it_off() {
    let h = Home::new("in");
    let said = h.run("done 10", Some(SESSION));
    assert!(said.contains(&format!("session {SESSION}")), "{said}");
    assert_eq!(
        h.file(),
        format!("## [done] a\n`10` `x`\\\n`{SESSION}`\n\nBody.\n")
    );
    // the chip is kept by `tf list --full`, and is no tag
    assert!(h.run("list --state done --full", None).contains(SESSION));
    h.run("todo 10", Some(SESSION));
    assert_eq!(h.file(), "## [todo] a\n`10` `x`\n\nBody.\n");
}

#[test]
fn done_outside_claude_or_with_a_bad_variable_writes_none() {
    for (name, session) in [("out", None), ("bad", Some("not-a-uuid"))] {
        let h = Home::new(name);
        let said = h.run("done 10", session);
        assert!(said.contains("no session id written"), "{said}");
        assert_eq!(h.file(), "## [done] a\n`10` `x`\n\nBody.\n");
    }
}
