//! `tf stop`: the only command that stops the server of `tf ui`. It asks the server what still works
//! (`GET /work`) and, when something does, asks the owner before it goes on.

use crate::{index, ui};
use std::io::{BufRead, IsTerminal, Write};
use std::process::ExitCode;
use std::thread;
use std::time::Duration;

pub const USAGE: &str = "usage: tf stop [--yes]
  stops the server of `tf ui`: the page and the window stay open and say so, and `tf ui` starts it again.
  When agent sessions or queued plans still work it names them and asks first; with no terminal to
  ask in it refuses.
  --yes  do not ask";

/// What a stop does to the work that goes on.
const MEANS: &str =
    "after a stop the agents that implement go on, but the page does not see their end; \
the plans that are being made are lost; the queue goes on with the next `tf ui`";

/// Whether the owner says yes to the question. Anything but `y` or `yes` is a no.
fn agrees(answer: &str) -> bool {
    matches!(answer.trim().to_lowercase().as_str(), "y" | "yes")
}

fn stop(yes: bool) -> Result<(), String> {
    let home = index::home().ok_or("tf stop: $HOME is not set")?;
    let Some(port) = ui::running_port(&home) else {
        let _ = std::fs::remove_file(ui::record(&home));
        println!("tf stop: no server is running");
        return Ok(());
    };
    let (status, work) = ui::request(port, "GET", "/work", "")
        .ok_or("tf stop: the server does not say what still works")?;
    if status != 200 {
        return Err(format!("tf stop: {}", work.trim()));
    }
    if !work.trim().is_empty() && !yes {
        println!("still working:\n{}\n{MEANS}", work.trim_end());
        if !std::io::stdin().is_terminal() {
            return Err("tf stop: not stopped, `tf stop --yes` stops it all the same".into());
        }
        print!("stop anyway? [y/N] ");
        let _ = std::io::stdout().flush();
        let mut answer = String::new();
        let _ = std::io::stdin().lock().read_line(&mut answer);
        if !agrees(&answer) {
            println!("tf stop: not stopped");
            return Ok(());
        }
    }
    let said = ui::request(port, "POST", "/stop", "yes");
    if let Some((status, why)) = said.filter(|s| s.0 != 200) {
        return Err(format!("tf stop: {status}: {}", why.trim()));
    }
    for _ in 0..50 {
        if !ui::answers(port) {
            println!("tf stop: stopped http://127.0.0.1:{port}/");
            return Ok(());
        }
        thread::sleep(Duration::from_millis(100));
    }
    Err(format!("tf stop: the server still answers on port {port}"))
}

pub fn run(args: &[String]) -> ExitCode {
    let yes = match args {
        [] => false,
        [a] if a == "--yes" => true,
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match stop(yes) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_yes_is_a_yes() {
        assert!(agrees("y\n") && agrees(" Yes \n"));
        assert!(!agrees("\n") && !agrees("") && !agrees("no") && !agrees("yep"));
    }
}
