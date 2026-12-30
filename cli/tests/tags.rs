use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{fs, process::Command};

const TEN: &str = "one two three four five six seven eight nine ten";

/// A fake `$HOME` with the project `app` registered, one task in it.
struct Home(PathBuf);

impl Home {
    fn new() -> Home {
        // the tests of this file run side by side
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("tf-tags-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join(".tf")).unwrap();
        fs::create_dir_all(root.join("app/.tf")).unwrap();
        // the tmp folder of macOS is a symlink: the index has the real paths
        let root = fs::canonicalize(&root).unwrap();
        let app = root.join("app");
        fs::write(app.join(".tf/tf.md"), "## [todo] a\n`1` `cli`\n").unwrap();
        fs::write(root.join(".tf/projects"), format!("{}\n", app.display())).unwrap();
        Home(root)
    }

    /// The exit code, stdout and stderr of `tf <args>` in the project.
    fn tf(&self, args: &[&str]) -> (i32, String, String) {
        let out = Command::new(env!("CARGO_BIN_EXE_tf"))
            .current_dir(self.0.join("app"))
            .env("HOME", &self.0)
            .args(args)
            .output()
            .unwrap();
        let text = |b| String::from_utf8(b).unwrap();
        (
            out.status.code().unwrap(),
            text(out.stdout),
            text(out.stderr),
        )
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_long_title_is_for_the_owner_only() {
    let h = Home::new();
    let file = h.0.join("app/.tf/tf.md");
    let (fits, long) = ("a".repeat(50), "b".repeat(51));
    let (code, _, err) = h.tf(&["new", "--agent", &long]);
    assert!(code != 0 && err.contains("51 characters"), "{err}");
    assert!(!fs::read_to_string(&file).unwrap().contains(&long));
    assert_eq!(h.tf(&["new", "--agent", &fits]).0, 0);
    assert_eq!(h.tf(&["new", &long]).0, 0);
    let text = fs::read_to_string(&file).unwrap();
    assert!(text.contains(&fits) && text.contains(&long));
}

#[test]
fn a_tag_is_described_listed_found_and_shown_to_who_writes_it() {
    let h = Home::new();
    let file = h.0.join("app/.tf/tags.md");
    assert_eq!(h.tf(&["tags"]).1, "cli\t1\tno description\n");
    let (code, _, err) = h.tf(&["tags", "set", "cli", "too short"]);
    assert_eq!(code, 1);
    assert!(err.contains("this one has 2") && !file.exists(), "{err}");
    assert_eq!(h.tf(&["tags", "set", "a b", TEN]).0, 1);
    assert_eq!(h.tf(&["tags", "set", "cli", TEN]).0, 0);
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        format!("## `cli`\n\n{TEN}\n")
    );
    assert_eq!(
        h.tf(&["tags", "--search", "four five"]).1,
        format!("cli\t1\t{TEN}\n")
    );
    assert_eq!(h.tf(&["tags", "--search", "eleven"]).1, "");

    // the writer sees both tags, and the one with no description stops nothing
    let (code, out, _) = h.tf(&["new", "b", "--agent", "-t", "cli", "live"]);
    assert_eq!(code, 0);
    let want = format!(
        "tag cli: {TEN}\ntag live: no description: tf tags set live \"<10 to 30 words>\"\n"
    );
    assert!(out.starts_with("created ") && out.ends_with(&want), "{out}");
    assert!(h.tf(&["tags"]).1.contains("live\t1\tno description"));
    // the owner knows what they typed
    let (_, out, _) = h.tf(&["new", "c", "-t", "cli"]);
    assert!(!out.contains("tag cli"), "{out}");
}
