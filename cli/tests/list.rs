use std::{fs, process::Command};

const DATA: &str = r#"## ⬜ ship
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

## ❔ unrelated
`9`

## 🌱 prepare
`2` `cli`\
`<1`

## 💤 build
`3`\
`<1`

## 💤 design
`1`\
`<4` `<5` `<6`

## ✅ done
`4`

## 🪦 ~~rip~~
`5`

## 🔁 job
`6`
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
fn filters() {
    assert_eq!(list("-i"), "10\n9\n2\n");
    assert_eq!(list("-bi --sort id"), "1\n2\n3\n9\n10\n");
    assert_eq!(list("-bi --sort weight"), "9\n2\n3\n10\n1\n");
    assert_eq!(list("-t --tag cli --tag auth --project /app"), "ship\n");
    assert_eq!(
        list("-i --project / --state question --state draft"),
        "9\n2\n"
    );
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
        "../.tf/tf.md:1: ⬜ 10 [cli auth /app] ship\n"
    );
    assert_eq!(
        list("--full --id 10"),
        DATA.split("## ❔").next().unwrap().trim_end().to_owned() + "\n"
    );
    assert_eq!(list("-h"), run(DATA, "help list", 0));
    assert_eq!(list("--sort graph"), list("--sort graph"));
    assert_eq!(run("## 💤 wait\n`1`\n", "list --next", 0), "");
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
    run("## ⬜ missing id\n", "list", 1);
}
