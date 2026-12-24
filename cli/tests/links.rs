//! Links between the tasks of different registered `.tf`: one graph for every command.
use std::path::PathBuf;
use std::{fs, process::Command};

/// A fake `$HOME` with two registered projects. In `a`: 10 is blocked by 20 of `b`, 11 by 10. In
/// `b`: 20 is open, 21 is done and 22 is blocked by 11 of `a`.
struct Homes(PathBuf);

const A: &str = "## [todo] a ten\n`10`\\\n`<20`\n\n## [todo] a eleven\n`11`\\\n`<10`\n";
const B: &str =
    "## [todo] b twenty\n`20`\n\n## [todo] b later\n`22`\\\n`<11`\n\n## [done] b done\n`21`\n";

impl Homes {
    fn new(name: &str) -> Homes {
        let dir = std::env::temp_dir().join(format!("tf-links-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join(".tf")).unwrap();
        let home = fs::canonicalize(&dir).unwrap();
        let mut index = String::new();
        for (root, data) in [("a", A), ("b", B)] {
            fs::create_dir_all(home.join(root).join(".tf")).unwrap();
            fs::write(home.join(root).join(".tf/tf.md"), data).unwrap();
            index.push_str(&format!("{}\n", home.join(root).display()));
        }
        fs::write(home.join(".tf/projects"), index).unwrap();
        Homes(home)
    }
    fn run(&self, cwd: &str, args: &str, status: i32) -> (String, String) {
        let out = Command::new(env!("CARGO_BIN_EXE_tf"))
            .current_dir(self.0.join(cwd))
            .env("HOME", &self.0)
            .args(args.split_whitespace())
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(status), "{args}: {out:?}");
        (
            String::from_utf8(out.stdout).unwrap(),
            String::from_utf8(out.stderr).unwrap(),
        )
    }
    fn file(&self, root: &str) -> String {
        fs::read_to_string(self.0.join(root).join(".tf/tf.md")).unwrap()
    }
}

impl Drop for Homes {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn deps_follow_a_link_into_another_project() {
    let h = Homes::new("deps");
    assert_eq!(
        h.run("a", "deps 11", 0).0,
        "20[todo]@b->10[todo]->*11[todo]*\n"
    );
    // the same cone from the other side, and the lower cone across both files
    assert_eq!(
        h.run("b", "deps 22", 0).0,
        "20[todo]->10[todo]@a->11[todo]@a->*22[todo]*\n"
    );
    assert_eq!(
        h.run("a", "deps -r 20", 0).0,
        "*20[todo]@b*->10[todo]->11[todo]->22[todo]@b\n"
    );
    assert_eq!(h.run("a", "deps 99", 1).0, "");
}

#[test]
fn list_counts_a_blocker_of_another_project() {
    let h = Homes::new("list");
    assert_eq!(h.run("a", "list -i --ready", 0).0, "");
    assert_eq!(h.run("a", "list -i --blocked", 0).0, "10\n11\n");
    assert!(h
        .run("a", "list --blocked --id 10", 0)
        .0
        .contains("blocked by 20"));
    assert_eq!(h.run("a", "list -i --link <20", 0).0, "10\n");
    assert_eq!(h.run("b", "list -i --ready", 0).0, "20\n");
    assert_eq!(h.run("b", "list -i --sort graph", 0).0, "20\n22\n");
    // the first work item of `a` is a task of `b`: the row names its file
    let next = h.run("a", "list --next", 0).0;
    assert_eq!(
        next,
        format!("{}/b/.tf/tf.md:1: [todo] 20 b twenty\n", h.0.display())
    );
}

#[test]
fn done_waits_for_a_blocker_of_another_project() {
    let h = Homes::new("done");
    let (_, err) = h.run("a", "done 10", 1);
    assert!(
        err.contains("task 10 is blocked by the open task 20 of"),
        "{err}"
    );
    assert!(err.contains("b/.tf/tf.md"), "{err}");
    // a task is moved from its own project only
    let (_, err) = h.run("a", "done 20", 1);
    assert!(
        err.contains("task 20 is a task of") && err.contains("b/.tf/tf.md"),
        "{err}"
    );
    assert_eq!((h.file("a"), h.file("b")), (A.to_string(), B.to_string()));
    h.run("b", "done 20", 0);
    h.run("a", "done 10", 0);
    assert_eq!(h.run("a", "deps 11", 0).0, "*11[todo]*\n");
}

#[test]
fn new_links_to_another_project_on_its_own_side_only() {
    let h = Homes::new("new");
    let (out, _) = h.run("a", "new fresh --agent --after 20 21", 0);
    let id: u64 = out
        .lines()
        .next()
        .unwrap()
        .trim_start_matches("created ")
        .parse()
        .unwrap();
    assert!(h.file("a").contains(&format!("`{id}`\\\n`<20` `<21`")));
    assert_eq!(h.file("b"), B, "the other file is not written");
    assert_eq!(
        h.run("a", &format!("deps {id}"), 0).0,
        format!("20[todo]@b->*{id}[todo]*\n")
    );
    // unknown everywhere, and a cycle through the other file: 20 -> 10 -> 11, so 11 -> new -> 20
    let (_, err) = h.run("a", "new x --agent --after 99", 1);
    assert!(err.contains("no task with id 99"), "{err}");
    let (_, err) = h.run("a", "new y --agent --after 11 --before 20", 1);
    assert!(err.contains("cycle"), "{err}");
}

#[test]
fn a_shared_id_is_reported_and_the_own_task_wins() {
    let h = Homes::new("shared");
    fs::write(
        h.0.join("b/.tf/tf.md"),
        format!("{B}\n## [todo] b ten\n`10`\n"),
    )
    .unwrap();
    let (out, err) = h.run("b", "list -t --id 10", 0);
    assert_eq!(out, "b ten\n");
    assert!(
        err.contains("1 task id(s) of") && err.contains("(the first: 10)"),
        "{err}"
    );
    assert_eq!(err.lines().count(), 1, "{err}");
    assert_eq!(h.run("a", "list -t --id 10", 0).0, "a ten\n");
    let (out, _) = h.run("b", "sync", 0);
    assert!(out.contains("duplicate 1 id(s)"), "{out}");
}
