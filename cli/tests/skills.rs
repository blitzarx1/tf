use std::path::{Path, PathBuf};
use std::{fs, process::Command};

/// A temp tree: `<root>/home` is the fake `$HOME`, with the shipped `.tf/skill` in it.
struct Tree(PathBuf);

impl Tree {
    fn new(name: &str) -> Tree {
        let root = std::env::temp_dir().join(format!("tf-skills-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("home/.tf")).unwrap();
        // the tmp folder of macOS is a symlink: the paths the command prints are the real ones
        Tree(fs::canonicalize(&root).unwrap())
    }
    fn home(&self) -> PathBuf {
        self.0.join("home")
    }
    /// `<dir>/.tf/skill/<folder>/SKILL.md`.
    fn skill(&self, dir: &str, folder: &str, text: &str) -> PathBuf {
        let d = self.0.join(dir).join(".tf/skill").join(folder);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("SKILL.md"), text).unwrap();
        d.join("SKILL.md")
    }
    /// Makes `<dir>/.tf/tf.md` and registers `<dir>` in the index of the fake `$HOME`.
    fn register(&self, dir: &str) {
        let d = self.0.join(dir);
        fs::create_dir_all(d.join(".tf")).unwrap();
        fs::write(d.join(".tf/tf.md"), "").unwrap();
        let index = self.home().join(".tf/projects");
        let mut text = fs::read_to_string(&index).unwrap_or_default();
        text.push_str(&format!("{}\n", d.display()));
        fs::write(index, text).unwrap();
    }
    fn output(&self, cwd: &str) -> std::process::Output {
        fs::create_dir_all(self.0.join(cwd)).unwrap();
        Command::new(env!("CARGO_BIN_EXE_tf"))
            .current_dir(self.0.join(cwd))
            .env("HOME", self.home())
            .arg("skills")
            .output()
            .unwrap()
    }
    fn run(&self, cwd: &str) -> (String, String) {
        let out = self.output(cwd);
        assert_eq!(out.status.code(), Some(0), "{out:?}");
        (
            String::from_utf8(out.stdout).unwrap(),
            String::from_utf8(out.stderr).unwrap(),
        )
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn md(name: &str, description: &str) -> String {
    format!("---\nname: {name}\ndescription: {description}\n---\n\nbody\n")
}

fn line(name: &str, path: &Path, description: &str) -> String {
    format!("{name}\t{}\t{description}", path.display())
}

#[test]
fn nested_nearest_first_sorted_and_shipped_set_skipped() {
    let t = Tree::new("nested");
    let far_b = t.skill("home/work", "b", &md("work-b", "far b"));
    let far_a = t.skill("home/work", "a", &md("work-a", "far a"));
    let near = t.skill("home/work/proj", "z", &md("proj-z", "near z"));
    t.skill("home", "shipped", &md("tf-shipped", "the shipped set"));
    t.register("home/work");
    t.register("home/work/proj");
    let (out, err) = t.run("home/work/proj/src");
    assert_eq!(
        out,
        format!(
            "{}\n{}\n{}\n",
            line("proj-z", &near, "near z"),
            line("work-a", &far_a, "far a"),
            line("work-b", &far_b, "far b"),
        )
    );
    assert_eq!(err, "");
}

#[test]
fn same_name_is_shadowed_by_the_nearer_one() {
    let t = Tree::new("shadow");
    let far = t.skill("home/work", "x", &md("jira", "far"));
    let near = t.skill("home/work/proj", "x", &md("jira", "near"));
    t.register("home/work");
    t.register("home/work/proj");
    let (out, _) = t.run("home/work/proj");
    assert_eq!(
        out,
        format!(
            "{}\n{}\tshadowed by {}\n",
            line("jira", &near, "near"),
            line("jira", &far, "far"),
            near.display()
        )
    );
}

#[test]
fn broken_frontmatter_is_reported_and_skipped() {
    let t = Tree::new("broken");
    let ok = t.skill("home/work", "ok", &md("ok", "fine"));
    let bad = t.skill("home/work", "bad", "no frontmatter\n");
    t.register("home/work");
    let (out, err) = t.run("home/work");
    assert_eq!(out, format!("{}\n", line("ok", &ok, "fine")));
    assert!(err.contains(&bad.display().to_string()), "{err}");
}

#[test]
fn none_found_prints_nothing() {
    let t = Tree::new("none");
    t.skill("home", "shipped", &md("tf-shipped", "the shipped set"));
    let (out, err) = t.run("home/work/proj");
    assert_eq!((out.as_str(), err.as_str()), ("", ""));
}

#[test]
fn outside_home_a_registered_tf_above_is_visited() {
    let t = Tree::new("outside");
    let s = t.skill("elsewhere", "x", &md("outside", "not under home"));
    t.register("elsewhere");
    let (out, _) = t.run("elsewhere/deep");
    assert_eq!(out, format!("{}\n", line("outside", &s, "not under home")));
}

#[test]
fn a_tf_that_is_not_registered_is_refused() {
    let t = Tree::new("unregistered");
    t.skill("home/work", "x", &md("work-x", "far"));
    let near = t.skill("home/work/proj", "y", &md("proj-y", "near"));
    t.register("home/work");
    fs::write(near.parent().unwrap().join("../../tf.md"), "").unwrap();
    let out = t.output("home/work/proj/src");
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let err = String::from_utf8(out.stderr).unwrap();
    assert!(
        err.contains("home/work/proj/.tf is not registered") && err.contains("tf init"),
        "{err}"
    );
    assert!(out.stdout.is_empty());
}
