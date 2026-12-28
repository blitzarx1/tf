//! `tf work` prints what the commits of a task changed, and says what is missing.
use std::path::{Path, PathBuf};
use std::{fs, process::Command};

struct Home(PathBuf);

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn git(dir: &Path, args: &[&str]) -> String {
    let mut cmd = Command::new("git");
    let who = [
        "-c",
        "user.name=a",
        "-c",
        "user.email=a@b",
        "-c",
        "commit.gpgsign=false",
    ];
    let out = cmd.current_dir(dir).args(who).args(args).output().unwrap();
    assert!(out.status.success(), "{args:?}: {out:?}");
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

#[test]
fn the_files_the_changes_and_what_is_missing() {
    let dir = std::env::temp_dir().join(format!("tf-work-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join(".tf")).unwrap();
    fs::create_dir_all(dir.join("app")).unwrap();
    let home = Home(fs::canonicalize(&dir).unwrap());
    let app = home.0.join("app");
    git(&app, &["init", "-q"]);
    fs::write(app.join("one.txt"), "the first line\n").unwrap();
    fs::write(app.join("two.txt"), "another line\n").unwrap();
    git(&app, &["add", "."]);
    git(&app, &["commit", "-q", "-m", "two files"]);
    let hash = git(&app, &["rev-parse", "--short", "HEAD"]);
    let session = "d746a8bc-01a1-4548-94b5-e74de1e25e00";
    let tasks = format!(
        "## [done] a\n`10`\\\n`/app`\\\n`{session}` `@{hash}` `@deadbeef`\n\n## [done] b\n`11`\n"
    );
    fs::write(home.0.join(".tf/tf.md"), tasks).unwrap();
    let run = |args: &str| {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_tf"));
        cmd.current_dir(&home.0).env("HOME", &home.0).arg("work");
        let out = cmd.args(args.split_whitespace()).output().unwrap();
        let said = String::from_utf8(out.stdout).unwrap();
        (out.status.code().unwrap(), said)
    };
    let (code, said) = run("10");
    assert_eq!(code, 0);
    assert!(
        said.starts_with(&format!("commit {hash} two files\n")),
        "{said}"
    );
    assert!(
        said.contains("one.txt") && said.contains("two.txt"),
        "{said}"
    );
    assert!(!said.contains("the first line"), "{said}");
    assert!(said.contains("commit deadbeef is not in"), "{said}");
    let (_, said) = run("10 --diff one.txt");
    assert!(
        said.contains("+the first line") && !said.contains("two.txt"),
        "{said}"
    );
    let (_, said) = run("10 --diff none.txt");
    assert!(said.contains("changed none of these files"), "{said}");
    let (_, said) = run("10 --plan");
    assert!(said.contains("has no transcript"), "{said}");
    assert_eq!(run("11").1, "no commit is written on the task\n");
    assert_eq!(run("11 --plan").1, "no session is written on the task\n");
    assert_eq!(run("12").0, 1);
    assert_eq!(run("x").0, 2);
}
