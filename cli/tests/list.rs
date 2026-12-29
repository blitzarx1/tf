use std::{fs, process::Command};

const DATA: &str = r#"## [todo] ship
`10` `cli` `auth`\
`/app`\
`<3` `<2`

description

```
    ## fake
```

<details><summary>C · A</summary>

C: comment

A: secret

</details>

## [todo] unrelated
`9` `!question`

## [draft] prepare
`2` `cli`\
`<1`

## [backlog] build
`3`\
`<1`

## [backlog] design
`1`\
`<4` `<5` `<6`

## [done] done
`4`

## [rip] ~~rip~~
`5`

## [todo] job
`6` `!job`
"#;
fn run(data: &str, args: &str, status: i32) -> String {
    let dir = std::env::temp_dir().join(format!(
        "tf-list-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    fs::create_dir(&dir).unwrap();
    fs::create_dir(dir.join(".tf")).unwrap();
    fs::create_dir_all(dir.join("nested")).unwrap();
    let file = dir.join(".tf/tf.md");
    fs::write(&file, data).unwrap();
    // the cli finds a `.tf` by the index of `$HOME/.tf`, never by the disk: a home of its own
    let home = dir.join("home");
    fs::create_dir_all(home.join(".tf")).unwrap();
    let root = fs::canonicalize(&dir).unwrap();
    fs::write(home.join(".tf/projects"), format!("{}\n", root.display())).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_tf"))
        .current_dir(dir.join("nested"))
        .env("HOME", &home)
        .args(args.split_whitespace())
        .output()
        .unwrap();
    assert_eq!(fs::read_to_string(file).unwrap(), data);
    fs::remove_dir_all(dir).unwrap();
    assert_eq!(out.status.code(), Some(status), "{args}: {out:?}");
    if status != 0 {
        assert!(!out.stderr.is_empty());
        assert!(out.stdout.is_empty());
    }
    String::from_utf8(out.stdout).unwrap()
}
fn list(args: &str) -> String {
    run(DATA, &format!("list {args}"), 0)
}
#[test]
fn a_cause_is_a_neighbor_with_a_sign_of_its_own() {
    let data =
        "## [done] a\n`1`\n\n## [todo] bug\n`2` `!bug`\\\n`^1`\n\n## [todo] c\n`3`\\\n`<1`\n";
    let list = |args: &str| run(data, &format!("list -i --state all --link {args}"), 0);
    assert_eq!(list("^1"), "2\n");
    assert_eq!(list("1"), "2\n3\n");
    assert_eq!(list("2"), "1\n");
    assert_eq!(list("<1"), "3\n");
}
#[test]
fn filters() {
    assert_eq!(list("-i"), "10\n9\n2\n");
    assert_eq!(list("-bi --sort id"), "1\n2\n3\n9\n10\n");
    assert_eq!(list("-bi --sort weight"), "9\n2\n3\n10\n1\n");
    assert_eq!(list("-t --tag cli --tag auth --project /app"), "ship\n");
    assert_eq!(list("-i --project / --type question --type task"), "9\n2\n");
    // the status of a job is no answer to what is open: it is listed only when asked for
    assert_eq!(list("-i --state todo"), "10\n9\n");
    assert_eq!(list("-i --type job"), "6\n");
    assert_eq!(list("-i --state done --type job"), "");
    assert_eq!(list("-i --state all --link 1"), "2\n3\n4\n5\n6\n");
    assert_eq!(list("-i --state all --link >1"), "4\n5\n6\n");
    assert_eq!(list("-i --link <1"), "2\n");
    assert_eq!(list("-i --id 6 --id 4"), "4\n6\n");
    assert_eq!(list("-bi -r auth"), "10\n");
    assert_eq!(list("-i -r description"), "");
    assert_eq!(list("-i --scope text -r descr.*"), "10\n");
    assert_eq!(list("-i --scope text -r secret"), "");
    assert_eq!(list("-i --scope all -r secret"), "10\n");
}
#[test]
fn the_priority_is_a_filter_and_a_chip_of_the_row() {
    let data = "## [todo] a\n`1` `!bug` `+high` `t`\n\n## [todo] b\n`2`\n\n## [todo] c\n`3` `+medium`\n\n## [todo] d\n`4` `+low`\n";
    assert_eq!(run(data, "list -i --priority high", 0), "1\n");
    // with none set a task counts as medium
    assert_eq!(run(data, "list -i --priority medium", 0), "2\n3\n");
    let two = "list -i --priority high --priority low";
    assert_eq!(run(data, two, 0), "1\n4\n");
    assert!(run(data, "list --id 1", 0).contains("[todo] 1 [!bug +high t] a"));
    run(data, "list --priority urgent", 2);
}
#[test]
fn search_finds_as_the_page_does_the_closest_title_first() {
    // the letters of a word in one word of the title or of the description; the notes never
    assert_eq!(list("-i --state all --search shp"), "10\n");
    assert_eq!(list("-i --search descript"), "10\n");
    assert_eq!(list("-i --search dscrptn"), "10\n");
    assert_eq!(list("-i --search dscrptnx"), "");
    assert_eq!(list("-i --search secret"), "");
    // the earlier the letter stands in the title the closer; the description comes last
    assert_eq!(list("-i --state all --search d"), "1\n4\n3\n9\n10\n");
    // the other filters narrow it
    assert_eq!(list("-i --state done --search d"), "4\n");
    run(DATA, "list --search a --sort id", 2);
    run(DATA, "list --search a -r b", 2);
}
#[test]
fn context_prints_the_headers_of_a_level() {
    let rows = run(DATA, "context 2", 0);
    let ids: Vec<&str> = rows.lines().map(|l| l.split(' ').nth(2).unwrap()).collect();
    assert_eq!(ids, ["4", "5", "6", "1", "2", "10"]);
    assert!(
        rows.contains("../.tf/tf.md:23: [draft] 2 [cli] prepare\n"),
        "{rows}"
    );
    assert_eq!(run(DATA, "context 2 --level tags", 0), "");
    assert!(run(DATA, "context 2 --level project", 0).contains(" 9 [!question] unrelated"));
    assert_eq!(run(DATA, "context 2 --limit 2", 0).lines().count(), 2);
    run(DATA, "context 77", 1);
    run(DATA, "context", 2);
}
#[test]
fn the_type_and_the_status_are_two_filters() {
    let data = "## [todo] ship\n`3`\\\n`<2`\n\n## [todo] it breaks\n`2` `!bug` `cli`\n\n\
                ## [done] broke\n`1` `!bug`\n";
    let list = |args: &str| run(data, &format!("list {args}"), 0);
    // an open bug is listed with the open tasks, and it blocks as an open task does
    assert_eq!(list("-i"), "3\n2\n");
    assert_eq!(list("-i --type bug"), "2\n");
    assert_eq!(list("-i --type task"), "3\n");
    assert_eq!(list("-i --type bug --state done"), "1\n");
    assert_eq!(list("-i --type bug --state all"), "2\n1\n");
    assert_eq!(list("--next -i"), "2\n");
    assert_eq!(run(data, "deps 3", 0), "2[todo !bug]->*3[todo]*\n");
    assert!(list("").contains("[todo] 2 [!bug cli] it breaks"));
    run(data, "list --type bugs", 2);
    run(data, "list --state bug", 2);
}
#[test]
fn graph() {
    assert_eq!(list("--next -i"), "1\n");
    assert!(run(DATA, "deps 10", 0).starts_with("1[backlog]->3[backlog]->2[draft]"));
    assert_eq!(list("-bi --sort graph"), "1\n3\n2\n10\n9\n");
    assert_eq!(list("-i --sort graph"), "2\n10\n9\n");
    assert_eq!(list("-bi --ready"), "9\n1\n");
    assert_eq!(list("-i --blocked"), "10\n2\n");
    assert!(list("--tag auth --sort graph").contains("blocked by 3,2"));
    let cycle = DATA.replace("`<4`", "`<3`");
    run(&cycle, "list --next", 1);
    run(&cycle, "list --sort graph", 1);
}
#[test]
fn output() {
    assert_eq!(
        list("--limit 1"),
        "../.tf/tf.md:1: [todo] 10 [cli auth /app] ship\n"
    );
    assert_eq!(
        list("--full --id 10"),
        DATA.split("## [todo] unrelated")
            .next()
            .unwrap()
            .trim_end()
            .to_owned()
            + "\n"
    );
    assert_eq!(list("-h"), run(DATA, "help list", 0));
    assert_eq!(list("--sort graph"), list("--sort graph"));
    assert_eq!(run("## [backlog] wait\n`1`\n", "list --next", 0), "");
}
#[test]
fn errors() {
    for args in [
        "-r [",
        "--ready --blocked",
        "--next --sort id",
        "-it",
        "--limit abc",
        "--scope text",
        "--state unknown",
        "--id",
        "--unknown",
    ] {
        run(DATA, &format!("list {args}"), 2);
    }
    run("## [todo] missing id\n", "list", 1);
}

/// A fake `$HOME` with a `tf.md` of its own and two registered projects, `a` and `b`.
struct Homes(std::path::PathBuf);

impl Homes {
    fn new(name: &str) -> Homes {
        let dir = std::env::temp_dir().join(format!("tf-list-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let home = fs::canonicalize(&dir).unwrap();
        let mut index = String::new();
        for (root, data) in [
            ("", "## [todo] home\n`100`\n"),
            ("b", "## [todo] b one\n`20` `x`\n\n## [done] b done\n`21`\n"),
            ("a", "## [todo] a one\n`10` `x`\n\n## [todo] a two\n`11`\n"),
        ] {
            fs::create_dir_all(home.join(root).join(".tf")).unwrap();
            fs::write(home.join(root).join(".tf/tf.md"), data).unwrap();
            if !root.is_empty() {
                index.push_str(&format!("{}\n", home.join(root).display()));
            }
        }
        // an unsorted index is read sorted
        fs::write(home.join(".tf/projects"), index).unwrap();
        fs::create_dir_all(home.join("a/src")).unwrap();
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
}

impl Drop for Homes {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn all_and_root_read_the_other_projects() {
    let h = Homes::new("roots");
    let (a, b) = (h.0.join("a"), h.0.join("b"));
    // the nearest file only, as before
    assert_eq!(h.run("a/src", "list -i", 0).0, "10\n11\n");
    assert_eq!(
        h.run("a/src", "roots", 0).0,
        format!("{}\n{}\n{}\n", h.0.display(), a.display(), b.display())
    );
    // every registered file in the order of the index, from any folder
    for cwd in ["a/src", "b", ""] {
        assert_eq!(h.run(cwd, "list --all -i", 0).0, "100\n10\n11\n20\n");
    }
    assert_eq!(h.run("a", "list --all -i --tag x", 0).0, "10\n20\n");
    assert_eq!(h.run("a", "list --all -t --id 21", 0).0, "b done\n");
    assert_eq!(h.run("a", "list --all -i --limit 2", 0).0, "100\n10\n");
    // a root, given as `tf roots` prints it or relative; a row names its file
    let row = format!("{}/.tf/tf.md:1: [todo] 20 [x] b one\n", b.display());
    assert_eq!(
        h.run("a", &format!("list --root {}", b.display()), 0).0,
        row
    );
    assert_eq!(h.run("a", "list --root ../b", 0).0, row);
    let two = format!("list -i --root {} --root {}", b.display(), h.0.display());
    assert_eq!(h.run("a", &two, 0).0, "20\n100\n");
    assert_eq!(h.run("b", "list --next -i --root ../a", 0).0, "10\n");
}

#[test]
fn all_and_root_errors() {
    let h = Homes::new("root-errors");
    for args in ["list --all --next", "list --all --root a", "list --root"] {
        h.run("a", args, 2);
    }
    let (out, err) = h.run("a", "list --root src", 1);
    assert!(
        out.is_empty() && err.contains("is not the home folder of a registered .tf"),
        "{err}"
    );
    // a broken file of another project is reported and does not hide the rest
    fs::write(h.0.join("b/.tf/tf.md"), "## [todo] no id\n").unwrap();
    let (out, err) = h.run("a", "list --all -i", 1);
    assert_eq!(out, "100\n10\n11\n");
    assert!(
        err.starts_with("tf list: ") && err.contains("b/.tf/tf.md:1"),
        "{err}"
    );
    assert!(!err.contains("tf list: tf list"), "{err}");
    let (_, err) = h.run("b", "list", 1);
    assert!(
        err.starts_with("tf list: ") && !err.contains("tf list: tf list"),
        "{err}"
    );
}
