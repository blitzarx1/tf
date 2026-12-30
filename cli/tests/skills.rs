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
    /// `<dir>/.claude/skills/<folder>/SKILL.md`.
    fn skill(&self, dir: &str, folder: &str, text: &str) -> PathBuf {
        let d = self.0.join(dir).join(".claude/skills").join(folder);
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
        self.with(cwd, &[])
    }
    fn with(&self, cwd: &str, args: &[&str]) -> std::process::Output {
        fs::create_dir_all(self.0.join(cwd)).unwrap();
        Command::new(env!("CARGO_BIN_EXE_tf"))
            .current_dir(self.0.join(cwd))
            .env("HOME", self.home())
            .arg("skills")
            .args(args)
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
    let far_b = t.skill("home/work", "tf-work-b", &md("tf-work-b", "far b"));
    let far_a = t.skill("home/work", "tf-work-a", &md("tf-work-a", "far a"));
    let near = t.skill("home/work/proj", "tf-proj-z", &md("tf-proj-z", "near z"));
    t.skill(
        "home",
        "tf-home-shipped",
        &md("tf-home-shipped", "the shipped set"),
    );
    t.register("home/work");
    t.register("home/work/proj");
    let (out, err) = t.run("home/work/proj/src");
    assert_eq!(
        out,
        format!(
            "{}\n{}\n{}\n",
            line("tf-proj-z", &near, "near z"),
            line("tf-work-a", &far_a, "far a"),
            line("tf-work-b", &far_b, "far b"),
        )
    );
    assert_eq!(err, "");
}

#[test]
fn same_name_is_shadowed_by_the_nearer_one() {
    let t = Tree::new("shadow");
    let far = t.skill("home/work", "tf-work-jira", &md("tf-work-jira", "far"));
    let near = t.skill(
        "home/work/proj",
        "tf-proj-jira",
        &md("tf-proj-jira", "near"),
    );
    t.register("home/work");
    t.register("home/work/proj");
    let (out, _) = t.run("home/work/proj");
    assert_eq!(
        out,
        format!(
            "{}\n{}\tshadowed by {}\n",
            line("tf-proj-jira", &near, "near"),
            line("tf-work-jira", &far, "far"),
            near.display()
        )
    );
}

#[test]
fn broken_frontmatter_is_reported_and_skipped() {
    let t = Tree::new("broken");
    let ok = t.skill("home/work", "tf-work-ok", &md("tf-work-ok", "fine"));
    let bad = t.skill("home/work", "tf-work-bad", "no frontmatter\n");
    t.register("home/work");
    let (out, err) = t.run("home/work");
    assert_eq!(out, format!("{}\n", line("tf-work-ok", &ok, "fine")));
    assert!(err.contains(&bad.display().to_string()), "{err}");
}

#[test]
fn none_found_prints_nothing() {
    let t = Tree::new("none");
    t.skill(
        "home",
        "tf-home-shipped",
        &md("tf-home-shipped", "the shipped set"),
    );
    let (out, err) = t.run("home/work/proj");
    assert_eq!((out.as_str(), err.as_str()), ("", ""));
}

#[test]
fn outside_home_a_registered_tf_above_is_visited() {
    let t = Tree::new("outside");
    let s = t.skill(
        "elsewhere",
        "tf-elsewhere-x",
        &md("tf-elsewhere-x", "not under home"),
    );
    t.register("elsewhere");
    let (out, _) = t.run("elsewhere/deep");
    assert_eq!(
        out,
        format!("{}\n", line("tf-elsewhere-x", &s, "not under home"))
    );
}

#[test]
fn a_tf_that_is_not_registered_is_refused() {
    let t = Tree::new("unregistered");
    t.skill("home/work", "tf-work-x", &md("tf-work-x", "far"));
    let near = t.skill("home/work/proj", "tf-proj-y", &md("tf-proj-y", "near"));
    t.register("home/work");
    let tf = near.ancestors().nth(4).unwrap().join(".tf");
    fs::create_dir_all(&tf).unwrap();
    fs::write(tf.join("tf.md"), "").unwrap();
    let out = t.output("home/work/proj/src");
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let err = String::from_utf8(out.stderr).unwrap();
    assert!(
        err.contains("home/work/proj/.tf is not registered") && err.contains("tf init"),
        "{err}"
    );
    assert!(out.stdout.is_empty());
}

#[test]
fn a_new_skill_is_listed_and_one_that_exists_is_refused() {
    let t = Tree::new("new");
    t.register("home/My Work");
    let make = || {
        t.with(
            "home/My Work/sub",
            &["new", "jira", "-d", "Use when: a \"task\""],
        )
    };
    let out = make();
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let path =
        t.0.join("home/My Work/.claude/skills/tf-my-work-jira/SKILL.md");
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        format!("{}\n", path.display())
    );
    let (out, _) = t.run("home/My Work");
    assert_eq!(
        out,
        format!(
            "{}\n",
            line("tf-my-work-jira", &path, "Use when: a \"task\"")
        )
    );
    assert_eq!(make().status.code(), Some(1));
    let bad = t.with("home/My Work", &["new", "A b", "-d", "x"]);
    assert_eq!(bad.status.code(), Some(1));
}

#[test]
fn a_skill_of_the_project_is_none_of_tf_and_a_name_that_differs_is_reported() {
    let t = Tree::new("other");
    t.skill("home/work", "deploy", &md("deploy", "of the project"));
    t.skill("home/work", "tf-work-x", &md("x", "wrong name"));
    t.register("home/work");
    let (out, err) = t.run("home/work");
    assert_eq!(out, "");
    assert!(err.contains("its `name` is `x`"), "{err}");
}
