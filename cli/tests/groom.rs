//! The live grooms a task with the hook `groom` and writes the accepted result with its own `tf prepare`.
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::{fs, net::TcpStream, process::Command, thread, time::Duration};

/// A fake `$HOME` with a `claude` that says `said`; its live is stopped at the end, also when the test fails.
struct Home(PathBuf);

impl Home {
    fn new(md: &str, said: &str) -> Home {
        let dir =
            std::env::temp_dir().join(format!("tf-groom-{}-{}", std::process::id(), md.len()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join(".tf")).unwrap();
        fs::create_dir_all(dir.join("bin")).unwrap();
        let home = fs::canonicalize(&dir).unwrap();
        fs::write(home.join(".tf/tf.md"), md).unwrap();
        let line =
            serde_json::json!({"result": said, "usage": {"input_tokens": 1, "output_tokens": 1}});
        fs::write(home.join("said"), format!("{line}\n")).unwrap();
        let claude = home.join("bin/claude");
        let script = format!(
            "#!/bin/sh\ncat > /dev/null; cat '{}'\n",
            home.join("said").display()
        );
        fs::write(&claude, script).unwrap();
        fs::set_permissions(&claude, fs::Permissions::from_mode(0o755)).unwrap();
        Home(home)
    }

    fn tf(&self, args: &str) -> bool {
        let path = format!("{}:/usr/bin:/bin", self.0.join("bin").display());
        let out = Command::new(env!("CARGO_BIN_EXE_tf"))
            .current_dir(&self.0)
            .env("HOME", &self.0)
            .env("PATH", path)
            .args(args.split_whitespace())
            .output();
        out.unwrap().status.success()
    }

    fn call(&self, method: &str, path: &str, body: &str) -> String {
        let text = fs::read_to_string(self.0.join(".tf/.live")).unwrap();
        let port = text.lines().find_map(|l| l.strip_prefix("port=")).unwrap();
        let mut s = TcpStream::connect(format!("127.0.0.1:{port}")).unwrap();
        let n = body.len();
        let head = format!("Host: 127.0.0.1:{port}\r\nContent-Length: {n}\r\nConnection: close");
        write!(s, "{method} {path} HTTP/1.1\r\n{head}\r\n\r\n{body}").unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).unwrap();
        out
    }

    fn until(&self, text: &str) {
        for _ in 0..250 {
            if self.call("GET", "/graph?all=1", "").contains(text) {
                return;
            }
            thread::sleep(Duration::from_millis(20));
        }
        panic!(
            "the graph never held {text}: {}",
            self.call("GET", "/graph?all=1", "")
        );
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        self.tf("live stop");
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn an_accepted_result_is_in_the_file_as_tf_prepare_writes_it() {
    let said = r#"{"tags":["ui"],"after":[7],"before":[],"cause":[],"title":"a clear title","description":"it helps\n\n- a","type":"task","verdict":"rip","why":"7 did it","open":[]}"#;
    let md = "## [draft] raw words\n`30`\nas typed\n\n## [backlog] an old one\n`40`\nold text\n\n## [todo] ready\n`50`\nfirst text\n\n## [done] seven\n`7` `ui`\n";
    let h = Home::new(md, said);
    assert!(h.tf("live restart --no-open --port 0"));
    let file = || fs::read_to_string(h.0.join(".tf/tf.md")).unwrap();
    for (session, id, to, line) in [
        (1, "30", "todo", "## [todo] a clear title\n"),
        (2, "40", "rip", "## [rip] ~~a clear title~~\n"),
    ] {
        let said = h.call("POST", "/grooming", id);
        assert!(said.starts_with("HTTP/1.1 200"), "{said}");
        h.until("\"state\":\"ready\"");
        assert!(!file().contains(line));
        let said = h.call("POST", &format!("/grooming/{session}/{id}/accept"), to);
        assert!(said.starts_with("HTTP/1.1 200"), "{said}");
        assert!(file().contains(line), "{}", file());
    }
    // an open task is groomed again with words, and stays open
    let said = h.call("POST", "/grooming/50/regroom", "say why");
    assert!(said.starts_with("HTTP/1.1 200"), "{said}");
    h.until("\"state\":\"ready\"");
    let said = h.call("POST", "/grooming/3/50/accept", "todo");
    assert!(said.starts_with("HTTP/1.1 200"), "{said}");
    let note = "A: Wording before it was groomed again: ready\n\n   first text\n";
    assert!(file().contains(note), "{}", file());
    let text = file();
    assert!(
        text.contains("as typed") && text.contains("old text"),
        "{text}"
    );
    assert!(text.contains("7 did it") && text.contains("`<7`"), "{text}");
}

#[test]
fn an_edit_of_the_page_is_in_the_file_as_tf_edit_writes_it() {
    let md = "## [draft] raw words\n`30`\n\nas typed\n\n```\n    code\n```\n";
    let h = Home::new(md, "");
    assert!(h.tf("live restart --no-open --port 0"));
    let old = "as typed\n\n```\ncode\n```";
    let edit = |was: &str, desc: &str| {
        let body = serde_json::json!({"title": "my words", "desc": desc, "was_title": was, "was_desc": old});
        h.call("POST", "/task/30/edit", &body.to_string())
    };
    let file = || fs::read_to_string(h.0.join(".tf/tf.md")).unwrap();
    assert!(edit("other", "x").starts_with("HTTP/1.1 409"));
    assert_eq!(file(), md);
    // the title alone: the lines of the text stay as they are
    let said = edit("raw words", old);
    assert!(said.starts_with("HTTP/1.1 200"), "{said}");
    assert_eq!(file(), md.replace("raw words", "my words"));
    let said = edit("my words", "* one\n* two");
    assert!(said.starts_with("HTTP/1.1 200"), "{said}");
    assert_eq!(file(), "## [draft] my words\n`30`\n\n* one\n* two\n");
}
