mod init;
mod update;

use std::process::ExitCode;

const USAGE: &str = "usage: tf <command>\n\ncommands:\n  init    create the .tf folder of the current project\n  update  update tf in ~/.tf to the latest version and list the files touched";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("init") if args.len() == 1 => init::run(),
        Some("init") => {
            eprintln!("tf init takes no arguments\n\n{USAGE}");
            ExitCode::from(2)
        }
        Some("update") if args.len() == 1 => update::run(),
        Some("update") => {
            eprintln!("tf update takes no arguments\n\n{USAGE}");
            ExitCode::from(2)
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
