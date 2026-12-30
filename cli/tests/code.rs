//! `tf init --codegraph`, `tf code` and `tf skills` with a codegraph that only writes down how it was called.

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::{env, fs};

const FAKE: &str = r#"#!/bin/sh
echo "$DO_NOT_TRACK $*" >> "$HOME/calls"
[ -e "$HOME/broken" ] && { echo "no good" >&2; exit 3; }
if [ "$1" = init ]; then mkdir -p "$2/.codegraph" && : > "$2/.codegraph/codegraph.db"; fi
[ "$1" = sync ] || echo "said $1"
"#;

struct Home(PathBuf);

impl Home {
    fn new(name: &str) -> Home {
        let top = env::temp_dir().join(format!("tf-code-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&top);
        for d in ["app/src", "bin", ".tf"] {
            fs::create_dir_all(top.join(d)).unwrap();
        }
        let fake = top.join("bin/codegraph");
        fs::write(&fake, FAKE).unwrap();
        fs::set_permissions(&fake, fs::Permissions::from_mode(0o755)).unwrap();
        Home(fs::canonicalize(top).unwrap())
    }

    fn tf(&self, args: &[&str], with: bool) -> Output {
        let bin = self.0.join("bin");
        let path = if with { bin.to_str().unwrap() } else { "" };
        Command::new(env!("CARGO_BIN_EXE_tf"))
            .args(args)
            .current_dir(self.0.join("app/src"))
            .env("HOME", &self.0)
            .env("PATH", format!("{path}:/usr/bin:/bin"))
            .output()
            .unwrap()
    }

    fn calls(&self) -> String {
        let text = fs::read_to_string(self.0.join("calls")).unwrap_or_default();
        let _ = fs::remove_file(self.0.join("calls"));
        text.replace(self.0.to_str().unwrap(), "~")
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

#[test]
fn the_index_is_made_and_asked_for_the_project() {
    let h = Home::new("made");
    // the git repository is the project, from any folder of it
    let mut git = Command::new("git");
    let git = git.arg("init").arg("-q").arg(h.0.join("app"));
    assert!(git.status().unwrap().success());
    // with no codegraph nothing is written
    let o = h.tf(&["init", "--codegraph"], false);
    assert!(!o.status.success() && err(&o).contains("npm i -g"));
    assert!(!h.0.join("app/.tf").exists());
    assert!(h.tf(&["init"], true).status.success());
    assert_eq!(h.calls(), "", "it is asked for");
    assert!(!out(&h.tf(&["skills"], true)).contains("tf code"));
    let o = h.tf(&["code", "query", "x"], true);
    assert!(!o.status.success() && err(&o).contains("no codegraph index here"));
    // a `.tf` that exists gets the index too, once
    let o = h.tf(&["init", "--codegraph"], true);
    assert!(o.status.success(), "{}", err(&o));
    assert_eq!(h.calls(), "1 init ~/app --yes --local-only\n");
    assert!(out(&h.tf(&["init", "--codegraph"], true)).contains("exists already"));
    assert_eq!(h.calls(), "");
    // the agent is told, when it can ask
    assert!(out(&h.tf(&["skills"], true)).ends_with("prints how to ask it.\n"));
    assert_eq!(out(&h.tf(&["skills"], false)), "");
    assert!(out(&h.tf(&["code"], true)).contains("tf code explore"));
    assert_eq!(h.calls(), "", "the guide asks nothing");
    let o = h.tf(&["code", "callers", "held", "-l", "5"], true);
    assert_eq!(out(&o), "said callers\n");
    assert_eq!(h.calls(), "1 sync ~/app -q\n1 callers -p ~/app held -l 5\n");
    assert!(!h.tf(&["code", "uninit"], true).status.success());
    assert_eq!(h.calls(), "");
    let o = h.tf(&["code", "query", "x"], false);
    assert!(!o.status.success() && err(&o).contains("work without it"));
}

#[test]
fn a_codegraph_that_fails_is_said_so() {
    let h = Home::new("fails");
    fs::write(h.0.join("broken"), "").unwrap();
    let o = h.tf(&["init", "--codegraph"], true);
    assert!(!o.status.success() && err(&o).contains("made no index: no good"));
    assert!(h.0.join("app/src/.tf/tf.md").is_file(), "the `.tf` stands");
    fs::remove_file(h.0.join("broken")).unwrap();
    assert!(h.tf(&["init", "--codegraph"], true).status.success());
    fs::write(h.0.join("broken"), "").unwrap();
    let o = h.tf(&["code", "query", "x"], true);
    assert_eq!(o.status.code(), Some(3));
    assert!(err(&o).contains("may be old"));
}
