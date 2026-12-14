//! `tf update`: replaces the tf in `$HOME/.tf` with the latest one of the repository, and lists
//! every file it touched. It works from any folder: it uses `$HOME` and a temporary clone only.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::{env, fs};

use std::os::unix::fs::{symlink, PermissionsExt};

const DEFAULT_REPO: &str = "https://github.com/blitzarx1/tf";

/// What the update did: the files it touched (path and what happened) and how many it left alone.
#[derive(Debug, Default)]
pub struct Report {
    pub touched: Vec<(PathBuf, &'static str)>,
    pub unchanged: usize,
}

impl Report {
    fn touch(&mut self, path: &Path, what: &'static str) {
        self.touched.push((path.to_path_buf(), what));
    }
}

/// The text of the file `VERSION`: the release tag of the commit (no leading `v`), or the nearest
/// earlier tag plus `-dev`, or empty without tags; then the commit hash.
fn version_text(repo: &Path) -> Result<String, String> {
    let git = |args: &[&str]| -> Option<String> {
        let out = Command::new("git").arg("-C").arg(repo).args(args).output().ok()?;
        out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
    };
    let tag = git(&["describe", "--tags", "--exact-match"])
        .or_else(|| git(&["describe", "--tags", "--abbrev=0"]).map(|t| format!("{t}-dev")))
        .unwrap_or_default();
    let hash = git(&["rev-parse", "HEAD"]).ok_or("cannot read the commit of the clone")?;
    Ok(format!("{}\n{hash}\n", tag.strip_prefix('v').unwrap_or(&tag)))
}

/// `0.1.0 (a4ac87d)` from the text of a `VERSION` file.
fn show_version(text: &str) -> String {
    let mut lines = text.lines();
    let tag = lines.next().unwrap_or("");
    let hash: String = lines.next().unwrap_or("").chars().take(7).collect();
    if tag.is_empty() {
        format!("({hash})")
    } else {
        format!("{tag} ({hash})")
    }
}

/// Writes `data` to `dst` by a rename, never in place: a running binary may be reading it. Does
/// nothing and counts it as unchanged when `dst` has the same bytes.
fn put(data: &[u8], dst: &Path, mode: Option<u32>, r: &mut Report) -> std::io::Result<()> {
    let existed = dst.is_file();
    if existed && fs::read(dst)? == data {
        r.unchanged += 1;
        return Ok(());
    }
    if let Some(dir) = dst.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut name = dst.file_name().unwrap_or_default().to_os_string();
    name.push(".new");
    let tmp = dst.with_file_name(name);
    fs::write(&tmp, data)?;
    if let Some(m) = mode {
        fs::set_permissions(&tmp, fs::Permissions::from_mode(m))?;
    }
    fs::rename(&tmp, dst)?;
    r.touch(dst, if existed { "updated" } else { "created" });
    Ok(())
}

/// `dir/name` is a symlink to `target`; a copy or a wrong link is replaced.
fn link_skill(dir: &Path, name: &str, target: &Path, r: &mut Report) -> std::io::Result<()> {
    let link = dir.join(name);
    if fs::read_link(&link).is_ok_and(|t| t == target) {
        r.unchanged += 1;
        return Ok(());
    }
    fs::create_dir_all(dir)?;
    match fs::symlink_metadata(&link) {
        Ok(m) if m.is_dir() => fs::remove_dir_all(&link)?,
        Ok(_) => fs::remove_file(&link)?,
        Err(_) => {}
    }
    symlink(target, &link)?;
    r.touch(&link, "linked");
    Ok(())
}

/// Appends `line` to `file` (created if missing) unless it is already there as a whole line.
fn add_line(file: &Path, line: &str, r: &mut Report) -> std::io::Result<()> {
    let mut text = fs::read_to_string(file).unwrap_or_default();
    if text.lines().any(|l| l == line) {
        r.unchanged += 1;
        return Ok(());
    }
    let md = file.extension().is_some_and(|e| e == "md");
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    // Instructions files get a blank line first, so the line isn't glued to the last section.
    if md && !text.is_empty() {
        text.push('\n');
    }
    text.push_str(line);
    text.push('\n');
    let existed = file.exists();
    fs::write(file, text)?;
    r.touch(file, if existed { "line added" } else { "created, line added" });
    Ok(())
}

/// Installs the clone `src` (with its built cli `bin`) into `tf` (`$HOME/.tf`) and wires `home`.
/// `version` is the new text of `VERSION`.
pub fn install_from(
    src: &Path,
    bin: &Path,
    version: &str,
    home: &Path,
    shell: &str,
    r: &mut Report,
) -> std::io::Result<()> {
    let tf = home.join(".tf");
    put(&fs::read(bin)?, &tf.join("bin/tf"), Some(0o755), r)?;
    put(version.as_bytes(), &tf.join("VERSION"), None, r)?;

    let mut subskills = Vec::new();
    for e in fs::read_dir(src.join("skill"))? {
        let e = e?;
        let skill = e.path().join("SKILL.md");
        if e.path().is_dir() && skill.is_file() {
            let name = e.file_name().to_string_lossy().into_owned();
            put(&fs::read(&skill)?, &tf.join("skill").join(&name).join("SKILL.md"), None, r)?;
            subskills.push(name);
        }
    }
    subskills.sort();
    for f in ["AGENTS.md", "SKILL.md", "base.md"] {
        put(&fs::read(src.join("skill").join(f))?, &tf.join("skill").join(f), None, r)?;
    }

    for dir in [home.join(".claude/skills"), home.join(".agents/skills")] {
        link_skill(&dir, "tf", &tf.join("skill"), r)?;
        for name in &subskills {
            link_skill(&dir, name, &tf.join("skill").join(name), r)?;
        }
    }

    add_line(&home.join("CLAUDE.md"), "@.tf/skill/AGENTS.md", r)?;
    add_line(&home.join("AGENTS.md"), "Tasks: follow .tf/skill/AGENTS.md (tf task flow).", r)?;
    let rc = match shell {
        "zsh" => ".zshenv",
        "bash" => ".bashrc",
        _ => ".profile",
    };
    add_line(&home.join(rc), "export PATH=\"$HOME/.tf/bin:$PATH\"", r)?;

    // The script this command replaced is not kept in `~/.tf`.
    let old = tf.join("update.sh");
    if old.is_file() {
        fs::remove_file(&old)?;
        r.touch(&old, "removed (replaced by `tf update`)");
    }
    Ok(())
}

fn need(tool: &str, link: &str) -> Result<(), String> {
    let ok = Command::new(tool)
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    if ok {
        Ok(())
    } else {
        Err(format!("{tool} is required, install it: {link}"))
    }
}

fn sh(cmd: &mut Command, what: &str) -> Result<(), String> {
    match cmd.status() {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(format!("{what} failed ({s})")),
        Err(e) => Err(format!("{what} failed: {e}")),
    }
}

fn update() -> Result<(), String> {
    let home = PathBuf::from(env::var_os("HOME").ok_or("HOME is not set")?);
    let tf = home.join(".tf");
    if !tf.is_dir() {
        return Err(format!("no {}; run the installer first (see the README)", tf.display()));
    }
    need("git", "https://git-scm.com")?;
    need("cargo", "https://rustup.rs")?;
    let repo = env::var("TF_REPO").unwrap_or_else(|_| DEFAULT_REPO.to_string());

    let tmp = env::temp_dir().join(format!("tf-update-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let result = update_from(&repo, &tmp, &home, &tf);
    let _ = fs::remove_dir_all(&tmp);
    result
}

fn update_from(repo: &str, tmp: &Path, home: &Path, tf: &Path) -> Result<(), String> {
    let clone = tmp.join("tf");
    let mut git = Command::new("git");
    git.args(["clone", "-q", "--filter=blob:none"]);
    if let Ok(r) = env::var("TF_REF") {
        git.args(["--branch", &r]);
    }
    sh(git.arg(repo).arg(&clone), "git clone")?;
    let version = version_text(&clone)?;
    let old = fs::read_to_string(tf.join("VERSION")).map(|t| show_version(&t));
    let old = old.unwrap_or_else(|_| "unknown".into());

    // Build first: if it fails, nothing in `~/.tf` has changed.
    let manifest = clone.join("cli/Cargo.toml");
    if !manifest.is_file() {
        return Err(format!("no cli/ in {repo}"));
    }
    sh(
        Command::new("cargo")
            .args(["build", "-q", "--release", "--manifest-path"])
            .arg(&manifest),
        "cargo build",
    )?;

    let shell = env::var("SHELL").unwrap_or_default();
    let shell = Path::new(&shell).file_name().map(|s| s.to_string_lossy().into_owned());
    let mut r = Report::default();
    install_from(
        &clone,
        &clone.join("cli/target/release/tf"),
        &version,
        home,
        shell.as_deref().unwrap_or(""),
        &mut r,
    )
    .map_err(|e| format!("install failed: {e}"))?;

    for (path, what) in &r.touched {
        println!("  {}: {what}", path.display());
    }
    println!("  {} files and links unchanged", r.unchanged);
    let new = show_version(&version);
    if r.touched.is_empty() {
        println!("tf {new} in {} (already up to date)", tf.display());
    } else if old == new {
        println!("tf {new} in {} (same version, files refreshed)", tf.display());
    } else {
        println!("tf {old} -> {new} in {}", tf.display());
    }
    Ok(())
}

pub fn run() -> ExitCode {
    match update() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("tf update: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = env::temp_dir().join(format!("tf-update-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn fake_clone(root: &Path) -> (PathBuf, PathBuf) {
        let src = root.join("src");
        fs::create_dir_all(src.join("skill/tf-task")).unwrap();
        for f in ["AGENTS.md", "SKILL.md", "base.md", "tf-task/SKILL.md"] {
            fs::write(src.join("skill").join(f), format!("text of {f}")).unwrap();
        }
        let bin = root.join("tf-bin");
        fs::write(&bin, "binary").unwrap();
        (src, bin)
    }

    #[test]
    fn shows_versions() {
        assert_eq!(show_version("0.3.0\nb63fe36b6b9093c4\n"), "0.3.0 (b63fe36)");
        assert_eq!(show_version("\nabcdef0123\n"), "(abcdef0)");
    }

    #[test]
    fn put_touches_only_changed_files() {
        let d = tmp("put");
        let f = d.join("a/b.txt");
        let mut r = Report::default();
        put(b"one", &f, None, &mut r).unwrap();
        put(b"one", &f, None, &mut r).unwrap();
        put(b"two", &f, None, &mut r).unwrap();
        assert_eq!(r.touched, vec![(f.clone(), "created"), (f.clone(), "updated")]);
        assert_eq!(r.unchanged, 1);
        assert_eq!(fs::read(&f).unwrap(), b"two");
        assert!(!d.join("a/b.txt.new").exists());
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn install_lists_files_then_is_a_noop() {
        let d = tmp("install");
        let (src, bin) = fake_clone(&d);
        let home = d.join("home");
        fs::create_dir_all(home.join(".tf")).unwrap();
        fs::write(home.join(".tf/update.sh"), "old").unwrap();
        fs::write(home.join(".tf/tf.md"), "mine").unwrap();

        let mut r = Report::default();
        install_from(&src, &bin, "1.0\nabc\n", &home, "zsh", &mut r).unwrap();
        let paths: Vec<_> = r.touched.iter().map(|(p, _)| p.clone()).collect();
        assert!(paths.contains(&home.join(".tf/bin/tf")));
        assert!(paths.contains(&home.join(".tf/VERSION")));
        assert!(paths.contains(&home.join(".tf/skill/tf-task/SKILL.md")));
        assert!(paths.contains(&home.join(".claude/skills/tf")));
        assert!(paths.contains(&home.join(".zshenv")));
        assert!(r.touched.contains(&(
            home.join(".tf/update.sh"),
            "removed (replaced by `tf update`)"
        )));
        assert!(!home.join(".tf/update.sh").exists());
        assert_eq!(fs::read_to_string(home.join(".tf/tf.md")).unwrap(), "mine");
        let mode = fs::metadata(home.join(".tf/bin/tf")).unwrap().permissions().mode();
        assert_eq!(mode & 0o111, 0o111);

        let mut again = Report::default();
        install_from(&src, &bin, "1.0\nabc\n", &home, "zsh", &mut again).unwrap();
        assert!(again.touched.is_empty(), "{:?}", again.touched);

        // One changed skill file is the only one touched; VERSION too when the version moves.
        fs::write(src.join("skill/base.md"), "new base").unwrap();
        let mut third = Report::default();
        install_from(&src, &bin, "1.1\ndef\n", &home, "zsh", &mut third).unwrap();
        let paths: Vec<_> = third.touched.iter().map(|(p, _)| p.clone()).collect();
        assert_eq!(paths, vec![home.join(".tf/VERSION"), home.join(".tf/skill/base.md")]);
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_copy_is_replaced_by_a_link() {
        let d = tmp("link");
        let target = d.join("target");
        fs::create_dir_all(&target).unwrap();
        fs::create_dir_all(d.join("skills/tf")).unwrap();
        fs::write(d.join("skills/tf/x"), "copy").unwrap();
        let mut r = Report::default();
        link_skill(&d.join("skills"), "tf", &target, &mut r).unwrap();
        assert_eq!(fs::read_link(d.join("skills/tf")).unwrap(), target);
        link_skill(&d.join("skills"), "tf", &target, &mut r).unwrap();
        assert_eq!((r.touched.len(), r.unchanged), (1, 1));
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn add_line_is_idempotent_and_separates_markdown() {
        let d = tmp("line");
        let f = d.join("CLAUDE.md");
        fs::write(&f, "# mine").unwrap();
        let mut r = Report::default();
        add_line(&f, "@x", &mut r).unwrap();
        add_line(&f, "@x", &mut r).unwrap();
        assert_eq!(fs::read_to_string(&f).unwrap(), "# mine\n\n@x\n");
        assert_eq!((r.touched.len(), r.unchanged), (1, 1));
        fs::remove_dir_all(&d).unwrap();
    }
}
