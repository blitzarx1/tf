//! `tf code`: asks the codegraph index of a project, when it has one. codegraph is a program of its own, and
//! optional: tf finds it on the `PATH`, never installs it, and always runs it with no telemetry. The index is
//! `.codegraph/` in the home folder of a `.tf`; `tf init --codegraph` makes it, git does not see it, and it can
//! be deleted at any time. Without it, or without the program, the agent works as it always did.

use crate::index;
use std::ffi::OsStr;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::{env, fs};

pub const USAGE: &str = "usage: tf code
       tf code <command> [<argument>...]
  Asks the codegraph index of the nearest `.tf` that has one (`tf init --codegraph` makes it), brought
  up to date first. Without arguments it prints how an agent uses it. The commands, with the options
  codegraph gives them (`codegraph <command> --help`):
  explore <question>   the source of the symbols that matter and the calls between them
  query <text>         the symbols whose name is like it
  node <symbol>        one symbol: its source, who calls it and what it calls; `-f <file>` for a file
  callers|callees|impact <symbol>
                       who calls it, what it calls, what a change of it reaches
  affected <file>...   the test files that a change of these files reaches
  status               how big the index is
  The project is found by the folder: `-p` is refused. With no index, or no `codegraph` on the PATH, it
  says so and fails: work without it then";

/// How an agent uses the index: only a project that has one names it (`tf skills`).
const GUIDE: &str = "\
This project has an index of its code. Ask it before you search or read the code:

  tf code explore \"<question or names>\"   how something works, across files: the source comes with it
  tf code node <symbol>                    one symbol: its source, its callers and what it calls
  tf code query <text>                     where a symbol is, by a part of its name
  tf code callers|callees <symbol>         who calls it, what it calls
  tf code impact <symbol>                  what a change of it reaches; run it before you change one
  tf code affected <file>...               the tests to run after a change of these files

* The source it prints is the one on the disk now: do not read these lines again. Before you edit a file, read
  the lines you change.
* `--limit <n>` and, for explore, `--max-files <n>` keep an answer short; `-f <file>` picks one of several
  symbols of a name.
* It knows symbols of code only. Search texts, configuration and documents as you always do, and also what it
  does not find: no result is no proof.
* When it fails, go on without it.
";

/// The line of `tf skills` for a project that has an index: there is no file to read, so its path is `-`.
pub const LINE: &str = "tf code\t-\tThis project has an index of its code. Use before you search or read the code: `tf code` prints how to ask it.";

const NAME: &str = "codegraph";
const ASKS: [&str; 8] = [
    "explore", "query", "node", "callers", "callees", "impact", "affected", "status",
];

pub const INSTALL: &str = "npm i -g @colbymchenry/codegraph";

/// The program `codegraph` in the folders of `path`.
pub fn find(path: Option<&OsStr>) -> Option<PathBuf> {
    let runs = |p: &PathBuf| {
        fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    };
    env::split_paths(path?).map(|d| d.join(NAME)).find(runs)
}

/// Whether the project in `root` has an index.
pub fn has(root: &Path) -> bool {
    root.join(".codegraph").join("codegraph.db").is_file()
}

/// codegraph, with the `PATH` it was found in: it may need the `node` there.
fn command(program: &Path, path: Option<&OsStr>) -> Command {
    let mut cmd = Command::new(program);
    cmd.env("DO_NOT_TRACK", "1").env_remove("CODEGRAPH_DIR");
    if let Some(path) = path {
        cmd.env("PATH", path);
    }
    cmd
}

/// Makes the index of `root` with the codegraph of `path`; one that is there stays. Returns whether it was made.
pub fn init(root: &Path, path: Option<&OsStr>) -> Result<bool, String> {
    if has(root) {
        return Ok(false);
    }
    let program = find(path)
        .ok_or_else(|| format!("`codegraph` is not on the PATH: install it with `{INSTALL}`"))?;
    let mut cmd = command(&program, path);
    // `--local-only`: the folder of the index ignores itself in git
    cmd.arg("init")
        .arg(root)
        .args(["--yes", "--local-only"])
        .stdin(Stdio::null());
    let out = cmd.output().map_err(|e| format!("codegraph: {e}"))?;
    if out.status.success() && has(root) {
        return Ok(true);
    }
    let said = [&out.stderr, &out.stdout].map(|o| String::from_utf8_lossy(o).into_owned());
    let mut lines = said.iter().flat_map(|s| s.lines()).map(str::trim);
    let line = lines.rfind(|l| l.chars().any(char::is_alphanumeric));
    Err(format!(
        "codegraph made no index: {}",
        line.unwrap_or("it did not say why")
    ))
}

/// The nearest `.tf` of `dir` that has an index.
fn indexed(dir: &Path, home: Option<&Path>, entries: &[PathBuf]) -> Option<PathBuf> {
    index::chain(dir, home, entries)
        .into_iter()
        .find(|r| has(r))
}

/// Whether an agent that works in `dir` can ask an index.
pub fn usable(dir: &Path, home: Option<&Path>, entries: &[PathBuf]) -> bool {
    indexed(dir, home, entries).is_some() && find(env::var_os("PATH").as_deref()).is_some()
}

/// The arguments codegraph gets for `args` in the project `root`.
fn asked(args: &[String], root: &Path) -> Result<Vec<String>, String> {
    let (name, rest) = args.split_first().ok_or("no command")?;
    if !ASKS.contains(&name.as_str()) {
        return Err(format!("`{name}` is none of {}", ASKS.join(", ")));
    }
    let path = |a: &String| a.starts_with("-p") || a.starts_with("--path");
    if rest.iter().any(path) {
        return Err("the project is found by the folder: leave out `-p`".into());
    }
    let mut out = vec![name.clone()];
    if name != "status" {
        out.push("-p".into());
    }
    out.push(root.display().to_string());
    out.extend(rest.iter().cloned());
    Ok(out)
}

pub fn run(args: &[String]) -> ExitCode {
    let dir = env::current_dir().unwrap_or_default();
    let dir = fs::canonicalize(&dir).unwrap_or(dir);
    let home = index::home();
    let entries = home.as_deref().map(index::read).unwrap_or_default();
    let path = env::var_os("PATH");
    let Some(root) = indexed(&dir, home.as_deref(), &entries) else {
        eprintln!("tf code: no codegraph index here: work without it");
        return ExitCode::FAILURE;
    };
    let Some(program) = find(path.as_deref()) else {
        eprintln!("tf code: `codegraph` is not on the PATH: work without it");
        return ExitCode::FAILURE;
    };
    if args.is_empty() {
        print!("{GUIDE}");
        return ExitCode::SUCCESS;
    }
    let asked = match asked(args, &root) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("tf code: {e}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    // codegraph reads the index as it is: only a sync sees what was edited since
    let mut sync = command(&program, path.as_deref());
    sync.arg("sync").arg(&root).arg("-q").stdin(Stdio::null());
    if !sync.output().is_ok_and(|o| o.status.success()) {
        eprintln!("tf code: the index was not brought up to date: what it says may be old");
    }
    match command(&program, path.as_deref()).args(asked).status() {
        Ok(s) => ExitCode::from(s.code().and_then(|c| u8::try_from(c).ok()).unwrap_or(1)),
        Err(e) => {
            eprintln!("tf code: codegraph: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_question_goes_to_the_project_and_nowhere_else() {
        let of = |args: &[&str]| {
            let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
            asked(&args, Path::new("/h/app"))
        };
        assert_eq!(
            of(&["callers", "held", "-l", "5"]).unwrap(),
            ["callers", "-p", "/h/app", "held", "-l", "5"]
        );
        assert_eq!(of(&["status"]).unwrap(), ["status", "/h/app"]);
        for bad in [
            &["uninit"][..],
            &["init"],
            &["query", "x", "-p", "/other"],
            &["query", "x", "--path=/other"],
            &["query", "x", "-p/other"],
        ] {
            assert!(of(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn no_program_is_found_where_there_is_none() {
        assert_eq!(find(None), None);
        assert_eq!(find(Some(OsStr::new("/nowhere:/tmp/nope"))), None);
        let e = init(Path::new("/nowhere"), None).unwrap_err();
        assert!(e.contains(INSTALL), "{e}");
    }
}
