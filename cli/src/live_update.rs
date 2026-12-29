//! The version of tf on the live page and its update from there. The page asks for three things:
//! `check` compares the version of the server with the one of the repository, `update` runs `tf
//! update`, and `restart` does not wait for the plans. Nothing is asked of the repository before the
//! owner clicks `check for updates`.
//!
//! After the update the server restarts itself with the new `tf`, once no agent plans: a plan lives in
//! the memory of the server. The page loads itself again when it sees another version.

use crate::live::{detach, Shared};
use crate::{update, version};
use serde_json::{json, Value};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

/// How often the output of the update is read, and whether an agent still plans.
const LOOK: Duration = Duration::from_millis(500);
/// How long the restart may take before it is said to have failed: the server is gone by then.
const RESTART: Duration = Duration::from_secs(30);

/// How far the update is.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) enum Update {
    /// Nobody asked.
    #[default]
    Rest,
    Checking,
    Latest,
    /// The repository has another version: its name.
    Newer(String),
    /// `tf update` runs: the last line it said.
    Updating(String),
    /// The new version is installed, and the restart waits for the agents of these projects.
    Installed(String),
    Restarting,
    Failed(String),
}

impl Update {
    /// The version of this server and how far its update is, as the page reads it.
    pub(crate) fn json(&self) -> Value {
        let (state, note) = match self {
            Update::Rest => ("rest", ""),
            Update::Checking => ("checking", ""),
            Update::Latest => ("latest", ""),
            Update::Newer(name) => ("newer", name.as_str()),
            Update::Updating(line) => ("updating", line.as_str()),
            Update::Installed(who) => ("installed", who.as_str()),
            Update::Restarting => ("restarting", ""),
            Update::Failed(why) => ("failed", why.as_str()),
        };
        json!({
            "now": version::text(),
            "at": version::time(),
            "stable": version::is_stable(),
            "state": state,
            "note": note,
        })
    }

    /// Whether something runs that a click must not start a second time.
    fn runs(&self) -> bool {
        use Update::*;
        matches!(self, Checking | Updating(_) | Installed(_) | Restarting)
    }
}

/// What the update needs of the server: the `tf` it runs, the home folder, the `PATH` of the owner.
struct With {
    tf: PathBuf,
    home: PathBuf,
    path: Option<String>,
}

impl With {
    /// The installed `tf` with these arguments, as the owner would run it: not as the child of an agent.
    fn tf(&self, args: &[&str], out: File) -> std::io::Result<Command> {
        let mut cmd = Command::new(&self.tf);
        cmd.args(args)
            .env("HOME", &self.home)
            .current_dir(&self.home)
            .stdin(Stdio::null())
            .stdout(out.try_clone()?)
            .stderr(out);
        if let Some(path) = &self.path {
            cmd.env("PATH", path);
        }
        for (key, _) in std::env::vars_os() {
            let name = key.to_string_lossy();
            if name.starts_with("CLAUDE") || name.starts_with("TF_AGENT") {
                cmd.env_remove(&key);
            }
        }
        Ok(cmd)
    }
}

/// The last line of the file that says something.
fn last_line(file: &Path) -> String {
    let text = std::fs::read(file).unwrap_or_default();
    let text = String::from_utf8_lossy(&text);
    let mut lines = text.lines().rev().map(str::trim);
    lines.find(|l| !l.is_empty()).unwrap_or("").to_string()
}

fn set(shared: &Shared, to: Update) {
    let mut st = shared.state.lock().unwrap();
    st.update = to;
    st.render_and_tell(shared);
}

/// A click of the page: `check`, `update` or `restart`.
pub(crate) fn clicked(shared: &Arc<Shared>, what: &str) -> Result<(), &'static str> {
    let mut st = shared.state.lock().unwrap();
    let path = st.starter.path.clone();
    match what {
        "check" if !st.update.runs() => {
            st.update = Update::Checking;
            let shared = Arc::clone(shared);
            thread::spawn(move || {
                let found = update::other_version(path.as_deref());
                set(
                    &shared,
                    match found {
                        Ok(None) => Update::Latest,
                        Ok(Some(name)) => Update::Newer(name),
                        Err(e) => Update::Failed(e),
                    },
                );
            });
        }
        "update" if matches!(st.update, Update::Newer(_)) => {
            let home = st.home.clone().ok_or("no home folder")?;
            let tf = home.join(".tf/bin/tf");
            if !tf.is_file() {
                return Err("tf is not installed in ~/.tf");
            }
            st.update = Update::Updating(String::new());
            let shared = Arc::clone(shared);
            thread::spawn(move || {
                if let Err(e) = install(&shared, &With { tf, home, path }) {
                    set(&shared, Update::Failed(e));
                }
            });
        }
        "restart" if matches!(st.update, Update::Installed(_)) => st.update = Update::Restarting,
        "check" | "update" | "restart" => return Err("not now"),
        _ => return Err("not found"),
    }
    st.render_and_tell(shared);
    Ok(())
}

/// Runs `tf update`, waits until no agent plans, and starts the server again with the new `tf`.
fn install(shared: &Shared, with: &With) -> Result<(), String> {
    let log = with.home.join(".tf/.update.log");
    let see = |e: String| format!("{e}: see {}", log.display());
    let out = File::create(&log).map_err(|e| see(e.to_string()))?;
    let cmd = with.tf(&["update"], out.try_clone().map_err(|e| e.to_string())?);
    let child = cmd.and_then(|mut c| c.spawn());
    let mut child = child.map_err(|e| format!("cannot run {}: {e}", with.tf.display()))?;
    let done = loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break status;
        }
        set(shared, Update::Updating(last_line(&log)));
        thread::sleep(LOOK);
    };
    if !done.success() {
        return Err(see(format!("the update failed, {}", last_line(&log))));
    }
    set(shared, Update::Installed(String::new()));
    loop {
        let mut st = shared.state.lock().unwrap();
        let busy = st.busy();
        if st.update == Update::Restarting || busy.is_empty() {
            st.update = Update::Restarting;
            st.render_and_tell(shared);
            break;
        }
        st.update = Update::Installed(busy.join(", "));
        st.render_and_tell(shared);
        drop(st);
        thread::sleep(LOOK);
    }
    // it ends this server, so it must not be its child in any way that counts
    let cmd = with.tf(&["live", "restart", "--no-open"], out);
    let started = cmd.and_then(|mut c| {
        detach(&mut c);
        c.spawn()
    });
    let mut child = started.map_err(|e| see(e.to_string()))?;
    for _ in 0..RESTART.as_millis() / LOOK.as_millis() {
        if child
            .try_wait()
            .is_ok_and(|s| s.is_some_and(|s| !s.success()))
        {
            break;
        }
        thread::sleep(LOOK);
    }
    Err(see(format!(
        "installed, but the live did not restart, {}",
        last_line(&log)
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_reads_the_version_and_the_state() {
        let v = Update::Newer("0.4.0".into()).json();
        assert_eq!(v["now"], version::text());
        // the time of the commit, as git gives it
        assert_eq!(v["at"].as_u64(), version::time());
        assert!(version::commit().is_empty() || version::time() > Some(1_700_000_000));
        assert_eq!(
            (&v["state"], &v["note"]),
            (&"newer".into(), &"0.4.0".into())
        );
        assert_eq!(Update::default().json()["state"], "rest");
    }
}
