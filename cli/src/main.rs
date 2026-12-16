mod deps;
mod init;
mod live;
mod live_assets;
mod task;
mod tfmd;
mod update;
mod version;

use std::process::ExitCode;

const USAGE: &str = r#"usage: tf <command>

commands:
  init    create the .tf folder of the current project
  new     create a task: tf new <title> [--agent] [-t <tag>...] [-d <description>|-d -] [--after <id>...] [--before <id>...] [-b|-q]
  todo|backlog|done|rip <task_id>...
          move tasks to a state (done refuses while a blocking task is open)
  deps    show the tasks that block a task, its upper cone: tf deps <task_id> [-f] [-r] [-v] [-t] [-H] [--ref <ref>]
  live    serve the live graph of tf.md on 127.0.0.1: tf live [--port <n>] [--ref <ref>] [--no-open]
  update  update tf in ~/.tf to the latest version and list the files touched; does nothing when it
          is the latest: tf update [--force]
  version print the version of this tf: tag and commit
"#;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("init") if args.len() == 1 => init::run(),
        Some("init") => {
            eprintln!("tf init takes no arguments\n\n{USAGE}");
            ExitCode::from(2)
        }
        Some("update") if args.len() == 1 => update::run(false),
        Some("update") if args.len() == 2 && matches!(args[1].as_str(), "--force" | "-f") => {
            update::run(true)
        }
        Some("update") => {
            eprintln!("tf update takes only --force\n\n{USAGE}");
            ExitCode::from(2)
        }
        Some("version") if args.len() == 1 => version::run(),
        Some("version") => {
            eprintln!("tf version takes no arguments\n\n{USAGE}");
            ExitCode::from(2)
        }
        Some("new") => task::run_new(&args[1..]),
        Some("deps") => deps::run(&args[1..]),
        Some("live") => live::run(&args[1..]),
        Some(c @ ("todo" | "backlog" | "done" | "rip")) => {
            let state = match c {
                "todo" => task::State::Todo,
                "backlog" => task::State::Backlog,
                "done" => task::State::Done,
                _ => task::State::Rip,
            };
            task::run_state(c, state, &args[1..])
        }
        Some(other) => {
            eprintln!("tf: unknown command `{other}`\n\n{USAGE}");
            ExitCode::from(2)
        }
        None => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}
