mod account;
mod claude;
mod config;
mod context;
mod deps;
mod explain;
mod groom;
mod hook;
mod host;
mod images;
mod index;
mod init;
mod list;
mod live;
mod live_assets;
mod live_update;
mod models;
mod plan;
mod price;
mod progress;
mod resume;
mod service;
mod session;
mod session_hook;
mod skills;
mod store;
mod sync;
mod tags;
mod task;
mod tfmd;
mod transcript;
mod update;
mod version;
mod work;

use std::process::ExitCode;

const USAGE: &str = r#"usage: tf <command>

commands:
  init    create the .tf folder of the current project and register it in the index of ~/.tf
  sync    find every .tf below ~ and register it in the index: tf sync
  roots   print the home folder of every registered .tf, from the index: tf roots
  new     create a task, last of its priority in its group: tf new <title> [--agent] [--first] [-t <tag>...] [-d <description>|-d -] [--after <id>...] [--before <id>...] [--cause <id>...] [--priority <level>] [-b] [-q|--bug|--job]
  prepare rewrite a draft as an open task, a task of the backlog or an open one, and keep its original words in a note: tf prepare <task_id> --title <title> [-d <description>|-d -] [-t <tag>...] [--after <id>...] [--before <id>...] [--cause <id>...] [--bug|-q|--task] [--to todo|backlog|rip]
  edit    write the title or the description of a draft or of a task of the backlog anew: tf edit <task_id> [--title <title>] [-d <description>|-d -]
  todo|backlog|done|rip <task_id>...
          move tasks to a status (done refuses while a blocking task is open); the type stays
  type    set the type of tasks, in any status: tf type task|bug|question <task_id>...
  priority
          set the priority of tasks and move the open ones to it: tf priority high|medium|low|none <task_id>...
  list    list tasks from tf.md: tf list [filters] [--sort <order>] [--next]
  deps    show the tasks that block a task, its upper cone: tf deps <task_id> [-f] [-r] [-v] [-t] [-H] [--ref <ref>]
  context the headers of the tasks around the ones you work, level by level: tf context <task_id>... [--level cones|tags|project|all] [--limit N]
  work    what was done for a finished task: the files of its commits, their diff, its approved plan: tf work <task_id> [--diff [<path>...] | --plan]
  tags    list the tags with the number of their tasks and what each means, or describe one: tf tags [--tag <tag>]... [--search <text>] | set <tag> <description>
  live    open the one live graph of every registered .tf: tf live [stop|restart] [--port <n>] [--no-open]
  session hand the tasks of a plan to the running tf live: tf session start|update|end ...
  plan    propose tasks while in plan mode, nothing written until the approval: tf plan add|prepare|commit ...
  hook    what Claude Code runs as a hook, so that the live follows a session in plan mode: tf hook [--install]
  host    what Claude Code runs for an agent the live started, so that its questions and its plan wait on the page: tf host <session>
  resume  open a session of Claude Code in this terminal, in place of the agent the live runs on it: tf resume <session>
  skills  list the custom skills of the nearest .tf and of the ones above it: tf skills
  config  the settings of the project, how its sessions work and end: tf config [<key> <value>|-]
  update  update tf in ~/.tf to the latest version and list the files touched; does nothing when it
          is the latest: tf update [--force]
  version print the version of this tf: tag and commit
  help    tf help [<command>]; every command takes -h or --help as well
"#;

/// The commands that have a help text of their own.
#[cfg(test)]
const COMMANDS: [&str; 27] = [
    "init", "sync", "roots", "new", "prepare", "edit", "todo", "backlog", "done", "rip", "type",
    "priority", "list", "deps", "context", "work", "tags", "live", "session", "plan", "hook",
    "host", "resume", "skills", "config", "update", "version",
];

/// The help of a command: its usage and what its options do.
fn help(cmd: &str) -> Option<String> {
    let text = match cmd {
        "init" => "usage: tf init\n  creates the .tf folder (and its tf.md) of the current project and registers its home folder in\n  the index, $HOME/.tf/projects; a .tf that exists already is only registered. The other commands\n  find a .tf by that index (`tf roots` prints it)".to_string(),
        "sync" => sync::USAGE.to_string(),
        "roots" => index::ROOTS_USAGE.to_string(),
        "new" => task::NEW_USAGE.to_string(),
        "prepare" => task::PREPARE_USAGE.to_string(),
        "edit" => task::EDIT_USAGE.to_string(),
        "todo" | "backlog" | "done" | "rip" => format!(
            "usage: tf {cmd} <task_id>...\n  moves the tasks to the status `{cmd}`, to its group of the file (a task that is in that group\n  already keeps its place); a rip title is struck through; `done` refuses while a task it is\n  blocked by is open; the type of a task (`tf type`) stays, whatever its status\n{}",
            task::STATE_USAGE
        ),
        "type" => task::TYPE_USAGE.to_string(),
        "priority" => task::PRIORITY_USAGE.to_string(),
        "list" => list::USAGE.to_string(),
        "deps" => deps::USAGE.to_string(),
        "context" => context::USAGE.to_string(),
        "work" => work::USAGE.to_string(),
        "tags" => tags::USAGE.to_string(),
        "live" => live::USAGE.to_string(),
        "session" => session::USAGE.to_string(),
        "plan" => plan::USAGE.to_string(),
        "hook" => hook::USAGE.to_string(),
        "host" => host::USAGE.to_string(),
        "resume" => resume::USAGE.to_string(),
        "skills" => skills::USAGE.to_string(),
        "config" => config::USAGE.to_string(),
        "update" => "usage: tf update [--force]\n  updates tf in ~/.tf to the latest version and lists the files touched; does nothing when it\n  is the latest\n  --force, -f  update anyway".to_string(),
        "version" => "usage: tf version\n  prints the version of this tf: tag and commit".to_string(),
        _ => return None,
    };
    Some(text)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // help comes before everything else: a flag it recognises never reaches a command
    match args.first().map(String::as_str) {
        None => {}
        Some("-h" | "--help") => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Some("help") => {
            return match args.get(1).map(|c| (c, help(c))) {
                None => {
                    println!("{USAGE}");
                    ExitCode::SUCCESS
                }
                Some((_, Some(text))) => {
                    println!("{text}");
                    ExitCode::SUCCESS
                }
                Some((c, None)) => {
                    eprintln!("tf: no help for `{c}`\n\n{USAGE}");
                    ExitCode::from(2)
                }
            };
        }
        Some(cmd) => {
            if args[1..].iter().any(|a| a == "-h" || a == "--help") {
                if let Some(text) = help(cmd) {
                    println!("{text}");
                    return ExitCode::SUCCESS;
                }
            }
        }
    }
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
        Some("sync") => sync::run(&args[1..]),
        Some("roots") => index::run_roots(&args[1..]),
        Some("new") => task::run_new(&args[1..]),
        Some("prepare") => task::run_prepare(&args[1..]),
        Some("edit") => task::run_edit(&args[1..]),
        Some("list") => list::run(&args[1..]),
        Some("deps") => deps::run(&args[1..]),
        Some("context") => context::run(&args[1..]),
        Some("work") => work::run(&args[1..]),
        Some("tags") => tags::run(&args[1..]),
        Some("live") => live::run(&args[1..]),
        Some("session") => session::run(&args[1..]),
        Some("plan") => plan::run(&args[1..]),
        Some("hook") => hook::run(&args[1..]),
        Some("host") => host::run(&args[1..]),
        Some("resume") => resume::run(&args[1..]),
        Some("skills") => skills::run(&args[1..]),
        Some("config") => config::run(&args[1..]),
        Some("type") => task::run_type(&args[1..]),
        Some("priority") => task::run_priority(&args[1..]),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_command_has_a_help_and_is_in_the_usage() {
        for c in COMMANDS {
            let h = help(c).unwrap_or_else(|| panic!("no help for {c}"));
            assert!(h.starts_with(&format!("usage: tf {c}")), "{c}: {h}");
            assert!(
                USAGE.contains(&format!("\n  {c}"))
                    || ["todo", "backlog", "done", "rip"].contains(&c),
                "{c} is not in the usage"
            );
        }
        assert!(help("nope").is_none());
    }
}
