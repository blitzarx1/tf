//! The account of Claude Code on the live page: who is logged in, the login and the logout. All of it is
//! what `claude auth` says and does; tf keeps nothing of it. The email goes to the page of this machine
//! only: it is in no log and not in `.tf.db`.
//!
//! Claude Code is asked at the start of the server, when a page connects, after a login or a logout, and when an
//! agent failed, which may be for that. Nothing asks on a timer.

use crate::live::{clean_env, signal_group, Shared};
use serde_json::{json, Value};
use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

/// How long the owner has for the login in the browser.
const LOGIN: Duration = Duration::from_secs(600);

/// Who Claude Code works for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
enum Who {
    /// Claude Code did not say it, or not yet.
    #[default]
    Unknown,
    Out,
    In {
        email: String,
        /// The subscription, as Claude Code names it: `max`; empty for another kind of login.
        plan: String,
    },
}

/// What the page started and is not over.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
enum Doing {
    #[default]
    Nothing,
    /// The login waits for the browser, with the address it printed and the group of its process.
    Login {
        url: String,
        group: u32,
    },
    Logout,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Account {
    who: Who,
    doing: Doing,
    /// Why the last login or logout did not work.
    note: String,
    /// Claude Code is asked now.
    asked: bool,
}

impl Account {
    /// What the page shows; null while nothing is known.
    pub(crate) fn json(&self) -> Value {
        let (state, email, plan) = match &self.who {
            Who::Unknown => ("unknown", "", ""),
            Who::Out => ("out", "", ""),
            Who::In { email, plan } => ("in", email.as_str(), plan.as_str()),
        };
        let (doing, url) = match &self.doing {
            Doing::Nothing if self.who == Who::Unknown && self.note.is_empty() => {
                return Value::Null
            }
            Doing::Nothing => ("", ""),
            Doing::Login { url, .. } => ("login", url.as_str()),
            Doing::Logout => ("logout", ""),
        };
        json!({"state": state, "email": email, "plan": plan, "doing": doing, "url": url, "note": self.note})
    }
}

/// Who is logged in, of what `claude auth status --json` prints.
fn who(said: &str) -> Who {
    let v: Value = serde_json::from_str(said).unwrap_or_default();
    let text = |key: &str| v[key].as_str().unwrap_or_default().to_string();
    match v["loggedIn"].as_bool() {
        Some(true) => Who::In {
            email: text("email"),
            plan: text("subscriptionType"),
        },
        Some(false) => Who::Out,
        None => Who::Unknown,
    }
}

/// `claude auth <args>`, as the owner would run it: with the `PATH` of their shell and not as the child of an agent.
fn auth(path: Option<&str>, args: &[&str]) -> Command {
    let mut cmd = Command::new("claude");
    clean_env(&mut cmd, path);
    cmd.arg("auth").args(args).stdin(Stdio::null());
    cmd
}

/// Asks Claude Code who is logged in, unless it is asked already; the page hears of it.
pub(crate) fn ask(shared: &Arc<Shared>) {
    let mut st = shared.state.lock().unwrap();
    if !st.starter.account || std::mem::replace(&mut st.account.asked, true) {
        return;
    }
    drop(st);
    let shared = Arc::clone(shared);
    thread::spawn(move || look(&shared));
}

fn look(shared: &Shared) {
    let path = shared.state.lock().unwrap().starter.path.clone();
    let mut cmd = auth(path.as_deref(), &["status", "--json"]);
    // with nobody logged in it fails, and says so all the same
    let said = cmd.stderr(Stdio::null()).output();
    let said = said.map_or(Who::Unknown, |o| who(&String::from_utf8_lossy(&o.stdout)));
    let mut st = shared.state.lock().unwrap();
    st.account.asked = false;
    st.account.who = said;
    st.render_and_tell(shared);
}

/// A click of the page: `login`, `cancel` or `logout`. A logout while sessions run needs the word `yes`.
pub(crate) fn clicked(shared: &Arc<Shared>, what: &str, body: &str) -> Result<(), String> {
    let mut st = shared.state.lock().unwrap();
    // only a real server speaks of the account of this machine
    if !st.starter.account {
        return Err("not now".into());
    }
    let path = st.starter.path.clone();
    match (what, st.account.doing.clone()) {
        ("login", Doing::Nothing) => {
            // the subscription only
            let mut cmd = auth(path.as_deref(), &["login", "--claudeai"]);
            cmd.stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            // its own group: `cancel` ends what it started too
            std::os::unix::process::CommandExt::process_group(&mut cmd, 0);
            let child = match cmd.spawn() {
                Ok(child) => child,
                Err(e) => {
                    st.account.note = format!("cannot start `claude`: {e}");
                    st.render_and_tell(shared);
                    return Err(st.account.note.clone());
                }
            };
            st.account.note.clear();
            st.account.doing = Doing::Login {
                url: String::new(),
                group: child.id(),
            };
            let shared = Arc::clone(shared);
            thread::spawn(move || login(&shared, child));
        }
        ("cancel", Doing::Login { group, .. }) => signal_group("-TERM", group),
        ("logout", Doing::Nothing) => {
            let n = st.in_claude();
            if n > 0 && body.trim() != "yes" {
                return Err(format!("{n} sessions run and may fail"));
            }
            st.account.note.clear();
            st.account.doing = Doing::Logout;
            let shared = Arc::clone(shared);
            thread::spawn(move || {
                let mut cmd = auth(path.as_deref(), &["logout"]);
                let said = cmd.output();
                let failed = match said {
                    Ok(o) if o.status.success() => String::new(),
                    Ok(o) => format!("the logout ended with {}", o.status),
                    Err(e) => format!("cannot start `claude`: {e}"),
                };
                over(&shared, failed);
            });
        }
        ("login" | "cancel" | "logout", _) => return Err("not now".into()),
        _ => return Err("not found".into()),
    }
    st.render_and_tell(shared);
    Ok(())
}

/// The login or the logout is over; Claude Code says who is logged in now.
fn over(shared: &Shared, failed: String) {
    let mut st = shared.state.lock().unwrap();
    (st.account.doing, st.account.note) = (Doing::Nothing, failed);
    drop(st);
    look(shared);
}

/// The first address in what the login printed, once a space or the end of the line stands after it.
fn address(said: &str) -> Option<&str> {
    let from = &said[said.find("https://")?..];
    let end = from.find(|c: char| c.is_whitespace() || c.is_control())?;
    Some(&from[..end])
}

/// Follows the login until it is over. It opens the browser by itself; the page shows the address it prints, for a
/// browser that did not open. Its standard input stays open, for it may read a code there.
fn login(shared: &Arc<Shared>, mut child: Child) {
    let group = child.id();
    let input = child.stdin.take();
    for out in [
        child
            .stdout
            .take()
            .map(|x| Box::new(x) as Box<dyn Read + Send>),
        child
            .stderr
            .take()
            .map(|x| Box::new(x) as Box<dyn Read + Send>),
    ]
    .into_iter()
    .flatten()
    {
        let shared = Arc::clone(shared);
        thread::spawn(move || read_address(&shared, out, group));
    }
    let begun = std::time::Instant::now();
    let failed = loop {
        match child.try_wait() {
            Ok(Some(s)) if s.success() => break String::new(),
            // the owner canceled it, or nobody logged in: who is logged in says the rest
            Ok(Some(s)) if s.code().is_none() => break String::new(),
            Ok(Some(s)) => break format!("the login ended with {s}"),
            Ok(None) if begun.elapsed() > LOGIN => {
                signal_group("-KILL", group);
                let _ = child.wait();
                break "nobody logged in for 10 minutes".into();
            }
            Ok(None) => thread::sleep(Duration::from_millis(200)),
            Err(e) => break format!("the login was lost: {e}"),
        }
    };
    drop(input);
    over(shared, failed);
}

/// Reads all that the login prints, so that it never waits for a reader, and gives the page the address in it.
fn read_address(shared: &Shared, mut out: Box<dyn Read + Send>, group: u32) {
    let (mut said, mut part, mut found) = (String::new(), [0u8; 1024], false);
    while let Ok(n @ 1..) = out.read(&mut part) {
        if found {
            continue;
        }
        said.push_str(&String::from_utf8_lossy(&part[..n]));
        let Some(to) = address(&said) else { continue };
        found = true;
        let mut st = shared.state.lock().unwrap();
        if let Doing::Login { url, group: g } = &mut st.account.doing {
            if *g == group {
                *url = to.to_string();
            }
        }
        st.render_and_tell(shared);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_status_of_claude_says_who_is_logged_in() {
        let said =
            r#"{"loggedIn": true, "email": "a@b.c", "subscriptionType": "max", "orgName": "x"}"#;
        let is = Who::In {
            email: "a@b.c".into(),
            plan: "max".into(),
        };
        assert_eq!(who(said), is);
        assert_eq!(who(r#"{"loggedIn": false}"#), Who::Out);
        for none in ["", "command not found", "{}"] {
            assert_eq!(who(none), Who::Unknown, "{none}");
        }
        // nothing known is nothing shown
        assert_eq!(Account::default().json(), Value::Null);
        let account = Account {
            who: is,
            ..Account::default()
        };
        assert_eq!(account.json()["email"], "a@b.c");
    }

    #[test]
    fn the_address_of_the_login_is_read_when_all_of_it_is_there() {
        assert_eq!(
            address("Opening the browser...\nvisit: https://claude.ai/oa"),
            None
        );
        let all = "visit: https://claude.ai/oauth?code=true&x=1\nPaste";
        assert_eq!(address(all), Some("https://claude.ai/oauth?code=true&x=1"));
        assert_eq!(address("no address\n"), None);
    }
}
