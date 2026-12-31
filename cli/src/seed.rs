//! Seeding: a folder becomes a project of tf, set up as the owner chose. `tf init` and the window `seed a project`
//! of the page both call `seed`, so the same choices write the same files. It looks at all of them before it
//! writes, makes only what is not there, and no model takes part.

use crate::tfmd::World;
use crate::{codegraph, config, index, init, sync};
use std::ffi::OsStr;
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::{env, fs};

/// The draft the project starts with, for the agent that reads the project and says what tf needs in it.
const GROW: &str = "\
## [draft] grow the seed
`{id}`

This project was just seeded: its `.tf` has the defaults and what I chose, and knows nothing of the
project yet. Read the project, and propose in the plan what makes tf fit it:

* what `AGENTS.md` should say: the purpose, the layout, the commands to build and to test, the
  conventions that the code does not show by itself;
* the settings (`tf config`): the branch, the ends of a session, and the commands of a deploy.
  Only a plan whose end merges may be queued: at its end the work is in the default branch, that
  branch is checked out and nothing is uncommitted, for the next plan starts there. So with
  `merge: never` this project has no queue, unless its sessions work on the current branch
  (`branch: current`);
* custom skills (`tf skills new`) for the steps that this project does in its own way;
* session hooks (`.tf/hook/<name>.md`), only when one is worth its calls.

Ask me what the project does not say, and leave out what it does not need.

";

/// What the owner chose.
#[derive(Debug, Clone, Default)]
pub struct Seed {
    /// Makes a git repository, when there is none.
    pub git: bool,
    /// Adds the `.tf` to `.gitignore`.
    pub ignore: bool,
    /// Makes the codegraph index.
    pub codegraph: bool,
    /// Makes `AGENTS.md` with this text, and `CLAUDE.md` that imports it.
    pub agents: Option<String>,
    /// Starts with the draft `grow the seed`.
    pub grow: bool,
    /// The settings that are not the defaults (`config`).
    pub settings: Vec<(String, String)>,
}

/// What is in a folder before it is seeded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    /// Where the `.tf` goes: the root of the repository that holds the folder, else the folder.
    pub root: PathBuf,
    pub exists: bool,
    pub git: bool,
    /// It has a `.tf` with a `tf.md`.
    pub tf: bool,
    pub registered: bool,
    pub agents: bool,
    pub claude: bool,
    pub ignored: bool,
}

/// What a seeding did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Seeded {
    /// The files and folders it made or changed, by their paths in the project.
    pub made: Vec<String>,
    /// The id of the draft `grow the seed`.
    pub grow: Option<u64>,
    pub registered: bool,
    /// Why there is no index, when it was asked for: the rest stands.
    pub no_index: Option<String>,
}

fn git(root: &Path, args: &[&str]) -> Option<String> {
    let mut cmd = Command::new("git");
    let cmd = cmd.arg("-C").arg(root).args(args).stdin(Stdio::null());
    let out = cmd.output().ok()?;
    let said = String::from_utf8_lossy(&out.stdout).trim().to_string();
    out.status.success().then_some(said)
}

/// A link that leads nowhere is there too: nothing is written over it.
fn there(path: &Path) -> bool {
    path.symlink_metadata().is_ok()
}

/// The text of a new `AGENTS.md`.
pub fn agents_text(root: &Path) -> String {
    let name = root.file_name().unwrap_or_default().to_string_lossy();
    format!(
        "# {name}\n\nThe tasks of this project are in `.tf/tf.md`: work them with the skill `tf`.\n"
    )
}

/// What is in `dir`; a folder that is not there yet needs one above it.
pub fn look(dir: &Path, entries: &[PathBuf]) -> Result<Place, String> {
    let exists = dir.is_dir();
    if !exists && there(dir) {
        return Err(format!("{} is no folder", dir.display()));
    }
    let near = match exists {
        true => dir,
        false => dir
            .parent()
            .filter(|p| p.is_dir())
            .ok_or_else(|| format!("{}: the folder above it does not exist", dir.display()))?,
    };
    let repo = git(near, &["rev-parse", "--show-toplevel"]).filter(|r| !r.is_empty());
    let repo = repo.map(PathBuf::from);
    if let Some(repo) = repo.as_ref().filter(|_| !exists) {
        return Err(format!(
            "{} does not exist, and the folder above it is in the repository {}: a project is a whole repository",
            dir.display(),
            repo.display()
        ));
    }
    let root = repo.clone().unwrap_or_else(|| dir.to_path_buf());
    let ignored = repo.is_some() && git(&root, &["check-ignore", "-q", ".tf/tf.md"]).is_some();
    Ok(Place {
        exists,
        git: repo.is_some(),
        tf: index::tf_md(&root).is_file(),
        registered: entries.contains(&root),
        agents: there(&root.join("AGENTS.md")),
        claude: there(&root.join("CLAUDE.md")),
        ignored,
        root,
    })
}

/// Writes a file that is not there yet.
fn create(path: &Path, text: &str) -> Result<(), String> {
    let file = fs::File::options().write(true).create_new(true).open(path);
    file.and_then(|mut f| f.write_all(text.as_bytes()))
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// Seeds the folder `dir`: its project gets a `.tf` and what `of` says, and is registered in the index of `home`.
/// A project that has a `.tf` is only registered, and gets the codegraph index; another choice is refused there.
/// `path` is the `PATH` codegraph is looked for in.
pub fn seed(
    dir: &Path,
    of: &Seed,
    home: Option<&Path>,
    path: Option<&OsStr>,
) -> Result<Seeded, String> {
    let entries = home.map(index::read).unwrap_or_default();
    let place = look(dir, &entries)?;
    let root = place.root.as_path();
    let tf = root.join(".tf");
    if of.codegraph && !codegraph::has(root) && codegraph::find(path).is_none() {
        return Err(format!(
            "`codegraph` is not on the PATH, nothing written: install it with `{}`",
            codegraph::INSTALL
        ));
    }
    let more = of.git || of.ignore || of.agents.is_some() || of.grow || !of.settings.is_empty();
    if place.tf && more {
        return Err(format!(
            "{} exists already: it is not seeded again",
            tf.display()
        ));
    }
    if !place.tf && there(&tf) {
        return Err(format!("{} is there, with no tf.md in it", tf.display()));
    }
    if of.ignore && !place.git && !of.git {
        return Err("there is no git repository, so nothing can be ignored in it".into());
    }
    config::check(root, &of.settings)?;

    let mut done = Seeded::default();
    if !place.tf {
        let io = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
        if !place.exists {
            fs::create_dir(root).map_err(|e| io(root, e))?;
        }
        if of.git && !place.git {
            git(root, &["init", "-q"]).ok_or("`git init` failed")?;
            done.made.push(".git".into());
        }
        let roots = home.map(|h| index::roots(h, &entries)).unwrap_or_default();
        let world = World::of("init", &roots);
        let id = init::free_id(&world, init::unix_now());
        init::init_with(root, id).map_err(|e| io(&tf, e))?;
        done.made.push(".tf".into());
        if of.grow {
            let grow = init::free_id(&world, id + 1);
            let md = index::tf_md(root);
            let first = fs::read_to_string(&md).map_err(|e| io(&md, e))?;
            let text = GROW.replace("{id}", &grow.to_string()) + &first;
            fs::write(&md, text).map_err(|e| io(&md, e))?;
            done.grow = Some(grow);
        }
        if of.ignore && !place.ignored {
            let file = root.join(".gitignore");
            let mut text = match fs::read_to_string(&file) {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
                read => read.map_err(|e| io(&file, e))?,
            };
            if !text.is_empty() && !text.ends_with('\n') {
                text.push('\n');
            }
            fs::write(&file, text + ".tf/\n").map_err(|e| io(&file, e))?;
            done.made.push(".gitignore".into());
        }
        if !of.settings.is_empty() {
            let file = config::write(root, &of.settings)?;
            let file = file.strip_prefix(root).unwrap_or(&file);
            done.made.push(file.display().to_string());
        }
        if let Some(text) = &of.agents {
            let mut agents = place.agents;
            let text = text.replace("\r\n", "\n");
            // a project with a `CLAUDE.md` of its own has said what it wants to say
            if !agents && !place.claude && !text.trim().is_empty() {
                create(&root.join("AGENTS.md"), &format!("{}\n", text.trim()))?;
                done.made.push("AGENTS.md".into());
                agents = true;
            }
            if agents && !place.claude {
                create(&root.join("CLAUDE.md"), "@AGENTS.md\n")?;
                done.made.push("CLAUDE.md".into());
            }
        }
    }
    let home = home.ok_or("$HOME is not set, the `.tf` is not registered")?;
    let registered = init::register(&tf, home);
    done.registered = registered.map_err(|e| format!("{}: {e}", index::file(home).display()))?;
    if of.codegraph {
        match codegraph::init(root, path) {
            Ok(true) => done.made.push(".codegraph".into()),
            Ok(false) => {}
            Err(e) => done.no_index = Some(e),
        }
    }
    Ok(done)
}

/// The folder below `home` the owner typed on the page (`dev/app`, `~/dev/app`), as a real path. It may be missing,
/// but not the one above it. Nothing outside of `home`, and nothing of git or tf, is a project.
pub fn below(home: &Path, typed: &str) -> Result<PathBuf, String> {
    let typed = typed.trim().trim_end_matches('/');
    let dir = home.join(typed.strip_prefix("~/").unwrap_or(typed));
    let outside = || format!("`{typed}` is not below ~: run `tf init` in it");
    if typed.is_empty() || typed == "~" {
        return Err("the home folder is no project: type a folder below it".into());
    }
    if dir.components().any(|c| c == Component::ParentDir) {
        return Err("a path with `..` is not taken".into());
    }
    let real = match fs::canonicalize(&dir) {
        Ok(real) => real,
        Err(_) if there(&dir) => return Err(format!("`{typed}` leads nowhere")),
        Err(_) => {
            let above = dir.parent().and_then(|p| fs::canonicalize(p).ok());
            let name = dir.file_name().ok_or_else(outside)?;
            above
                .ok_or_else(|| format!("`{typed}`: the folder above it does not exist"))?
                .join(name)
        }
    };
    within(home, &real).then_some(real).ok_or_else(outside)
}

/// Whether the folder `real` may be a project: below `home`, and in no folder of git or tf.
fn within(home: &Path, real: &Path) -> bool {
    let rest = real.strip_prefix(home).ok();
    rest.is_some_and(|r| {
        let mut parts = r.components();
        let own = |c: Component| [".tf", ".git"].iter().any(|n| c.as_os_str() == *n);
        r.components().next().is_some() && !parts.any(own)
    })
}

/// `look` for a folder the page names.
pub fn look_below(home: &Path, typed: &str) -> Result<Place, String> {
    let place = look(&below(home, typed)?, &index::read(home))?;
    if !within(home, &place.root) {
        return Err(format!(
            "its repository is {}, which is no project below ~",
            place.root.display()
        ));
    }
    Ok(place)
}

/// The most folders and repositories the page gets.
const FOLDERS: usize = 20;
const REPOS: usize = 500;

/// A folder for the page: its path below `home`, and `tf`, `git` or nothing.
fn row(home: &Path, dir: &Path) -> (String, &'static str) {
    let is = match () {
        () if index::tf_md(dir).is_file() => "tf",
        () if dir.join(".git").exists() => "git",
        () => "",
    };
    (index::label(dir, Some(home)), is)
}

/// The folders that `typed` may become: the ones in its folder whose names begin as its last part does, sorted.
pub fn folders(home: &Path, typed: &str) -> Vec<(String, &'static str)> {
    let typed = typed.trim_start().trim_start_matches("~/");
    let (above, name) = typed.rsplit_once('/').unwrap_or(("", typed));
    // a path of its own (`/x`) is not one below home
    let above = Path::new(if typed.starts_with('/') && above.is_empty() {
        "/"
    } else {
        above
    });
    if above.components().any(|c| c == Component::ParentDir) {
        return Vec::new();
    }
    let real = fs::canonicalize(home.join(above)).ok();
    let real = real.filter(|r| r == home || within(home, r));
    let name = name.to_lowercase();
    let entries = real.and_then(|r| fs::read_dir(r).ok());
    let entries = entries.into_iter().flatten().flatten();
    let dirs = entries.filter(|e| e.file_type().is_ok_and(|t| t.is_dir()));
    let fits = |e: &fs::DirEntry| {
        let is = e.file_name().to_string_lossy().to_lowercase();
        let hidden = is.starts_with('.') && !name.starts_with('.');
        is.starts_with(&name) && !hidden && is != ".tf" && is != ".git"
    };
    let mut all: Vec<PathBuf> = dirs.filter(fits).map(|e| e.path()).collect();
    all.sort();
    all.iter().take(FOLDERS).map(|d| row(home, d)).collect()
}

/// The git repositories below `home` that are not registered, found by the walk of `tf sync`.
pub fn repos(home: &Path) -> Vec<(String, &'static str)> {
    let entries = index::read(home);
    let mut found = Vec::new();
    sync::walk(home, true, &|d| d.join(".git").exists(), &mut found);
    let new = found.iter().filter(|d| !entries.contains(d));
    new.take(REPOS).map(|d| row(home, d)).collect()
}

/// The flags of `tf init`, in the project `root`.
pub fn flags(args: &[String], root: &Path) -> Option<Seed> {
    let mut of = Seed::default();
    for a in args {
        match a.as_str() {
            "--git" => of.git = true,
            "--ignore" => of.ignore = true,
            "--agents" => of.agents = Some(agents_text(root)),
            "--grow" => of.grow = true,
            "--codegraph" => of.codegraph = true,
            _ => return None,
        }
    }
    Some(of)
}

/// `tf init` in the current folder: what it says on stdout, or why it failed.
pub fn from_cli(args: &[String]) -> Result<String, String> {
    let dir = env::current_dir().map_err(|e| format!("cannot read the current folder: {e}"))?;
    let root = init::project_root(&dir);
    let of = flags(args, &root).ok_or("bad arguments")?;
    let home = index::home();
    let home = home.as_deref();
    let done = seed(&dir, &of, home, env::var_os("PATH").as_deref())?;
    let mut out = String::new();
    for m in &done.made {
        out += &format!("created {}\n", root.join(m).display());
    }
    if done.registered {
        let file = home.map(|h| index::file(h).display().to_string());
        let tf = root.join(".tf");
        out += &format!(
            "registered {} in {}\n",
            tf.display(),
            file.unwrap_or_default()
        );
    }
    if let Some(why) = done.no_index {
        print!("{out}");
        return Err(why);
    }
    if out.is_empty() && of.codegraph {
        return Ok(format!(
            "{} exists already\n",
            root.join(".codegraph").display()
        ));
    }
    if out.is_empty() {
        let tf = root.join(".tf");
        return Err(format!("{} exists already; nothing written", tf.display()));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tfmd::parser::Document;

    /// A home folder with `dev` in it.
    fn home(name: &str) -> PathBuf {
        let d = env::temp_dir().join(format!("tf-seed-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("dev")).unwrap();
        d.canonicalize().unwrap()
    }

    fn all() -> Seed {
        Seed {
            git: true,
            ignore: true,
            codegraph: false,
            agents: Some("# mine\r\nbe brief\n\n".into()),
            grow: true,
            settings: vec![("merge".into(), "never".into())],
        }
    }

    fn read(path: PathBuf) -> String {
        fs::read_to_string(path).unwrap()
    }

    #[test]
    fn a_new_folder_gets_all_that_was_chosen() {
        let home = home("new");
        let app = home.join("dev/app");
        let done = seed(&app, &all(), Some(&home), None).unwrap();
        let settings = ".claude/skills/tf-app-settings/SKILL.md";
        let made = [
            ".git",
            ".tf",
            ".gitignore",
            settings,
            "AGENTS.md",
            "CLAUDE.md",
        ];
        assert_eq!(done.made, made);
        assert!(done.registered && done.no_index.is_none());
        assert_eq!(index::read(&home), [app.clone()]);
        assert_eq!(read(app.join(".gitignore")), ".tf/\n");
        assert_eq!(read(app.join("AGENTS.md")), "# mine\nbe brief\n");
        assert_eq!(read(app.join("CLAUDE.md")), "@AGENTS.md\n");
        assert_eq!(config::read(&app).unwrap().0.choices[2], "never");
        // the draft stands before the task of the init, as `tf` itself writes them
        let text = read(index::tf_md(&app));
        let doc = Document::parse(&text);
        assert_eq!(doc.render(), text);
        let ids: Vec<Option<u64>> = doc.tasks.iter().map(|t| t.id).collect();
        assert_eq!(ids.len(), 2);
        assert_eq!(ids[0], done.grow);
        assert_eq!(ids[0].unwrap(), ids[1].unwrap() + 1);
        assert!(text.starts_with("## [draft] grow the seed\n"));
        assert!(text.lines().all(|l| l.chars().count() <= 100));
        let place = look(&app, &index::read(&home)).unwrap();
        assert!(place.git && place.tf && place.registered && place.ignored);
        // it is not seeded twice
        let e = seed(&app, &all(), Some(&home), None).unwrap_err();
        assert!(e.contains("exists already"), "{e}");
        assert_eq!(read(index::tf_md(&app)), text);
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn what_is_there_stays_as_it_is() {
        let home = home("there");
        let app = home.join("dev/app");
        fs::create_dir_all(app.join("src")).unwrap();
        git(&app, &["init", "-q"]).unwrap();
        fs::write(app.join(".gitignore"), "target").unwrap();
        fs::write(app.join("AGENTS.md"), "theirs").unwrap();
        // from a folder of it, the `.tf` goes to the root of the repository
        let done = seed(&app.join("src"), &all(), Some(&home), None).unwrap();
        assert!(!done.made.contains(&".git".to_string()));
        assert_eq!(read(app.join(".gitignore")), "target\n.tf/\n");
        assert_eq!(read(app.join("AGENTS.md")), "theirs");
        assert_eq!(read(app.join("CLAUDE.md")), "@AGENTS.md\n");
        // with a `CLAUDE.md` of its own a project gets neither
        let own = home.join("dev/own");
        fs::create_dir(&own).unwrap();
        fs::write(own.join("CLAUDE.md"), "theirs").unwrap();
        seed(&own, &all(), Some(&home), None).unwrap();
        assert_eq!(read(own.join("CLAUDE.md")), "theirs");
        assert!(!own.join("AGENTS.md").exists());
        // a `.tf` that is not registered is only registered
        index::write(&home, &[]).unwrap();
        let text = read(index::tf_md(&own));
        let done = seed(&own, &Seed::default(), Some(&home), None).unwrap();
        assert!(done.registered && done.made.is_empty());
        assert_eq!(read(index::tf_md(&own)), text);
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn a_choice_that_cannot_be_kept_writes_nothing() {
        let home = home("nothing");
        let app = home.join("dev/app");
        let with = |change: fn(&mut Seed)| {
            let mut of = all();
            change(&mut of);
            seed(&app, &of, Some(&home), None).unwrap_err()
        };
        with(|s| s.settings.push(("push".into(), "maybe".into())));
        with(|s| s.settings.push(("nope".into(), "x".into())));
        assert!(with(|s| s.codegraph = true).contains("npm i -g"));
        assert!(with(|s| s.git = false).contains("no git repository"));
        assert!(!app.exists() && index::read(&home).is_empty());
        let deep = home.join("dev/no/app");
        assert!(seed(&deep, &all(), Some(&home), None).is_err());
        assert!(!home.join("dev/no").exists());
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn the_page_names_folders_below_home_only() {
        let home = home("below");
        for d in ["dev/app", "dev/Apple", "dev/.hid", ".tf", "dev/b/.tf"] {
            fs::create_dir_all(home.join(d)).unwrap();
        }
        fs::write(home.join("dev/b/.tf/tf.md"), "").unwrap();
        git(&home.join("dev/app"), &["init", "-q"]).unwrap();
        std::os::unix::fs::symlink("/", home.join("dev/out")).unwrap();
        for ok in ["dev/app", "~/dev/app/", " dev/new"] {
            assert!(look_below(&home, ok).is_ok(), "{ok}");
        }
        for bad in [
            "",
            "~",
            "~/",
            "dev/../..",
            "/etc",
            "dev/out",
            "dev/out/etc",
            ".tf",
            "dev/b/.tf",
            "dev/app/.git",
            "no/new",
            "dev/app/new",
        ] {
            assert!(look_below(&home, bad).is_err(), "{bad}");
        }
        let of = |typed: &str| folders(&home, typed);
        let app = ("dev/app".to_string(), "git");
        assert_eq!(of("dev/a"), [("dev/Apple".to_string(), ""), app.clone()]);
        assert_eq!(of("~/dev/b"), [("dev/b".to_string(), "tf")]);
        assert_eq!(of("dev/.h"), [("dev/.hid".to_string(), "")]);
        assert_eq!(of("de"), [("dev".to_string(), "")]);
        assert!(of("dev/out/").is_empty() && of("../").is_empty() && of("/").is_empty());
        assert_eq!(repos(&home), [app]);
        index::add(&home, &[home.join("dev/app")]).unwrap();
        assert!(repos(&home).is_empty());
        fs::remove_dir_all(home).unwrap();
    }
}
