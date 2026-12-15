//! `tf chain <id> [-f] [-r] [-v]`: the chain of the tasks that block a task and that it blocks, on
//! one line in the order of the work: `1[done]>*2[todo]*>3[todo]`. The task asked for is marked
//! with `*`. `-r` reverses the order (`<`, `^`), `-v` puts a task on each line (`v` between).

use crate::tfmd::graph::{Dir, Graph};
use crate::tfmd::{self, parser::Document};
use std::process::ExitCode;

/// The chain of `id` as text, and whether a cycle was met.
fn chain_text(doc: &Document, id: u64, o: &Opts) -> Result<(String, bool), String> {
    if doc.find(id).is_none() {
        return Err(format!("no task with id {id}"));
    }
    let g = Graph::new(doc);
    let keep = |t: u64| o.full || g.pic(t).is_some_and(|p| p.is_open());
    let (before, ca) = g.chain(id, Dir::BlockedBy, keep);
    let (after, cb) = g.chain(id, Dir::Blocking, keep);
    let item = |t: u64| {
        let state = g.pic(t).map_or("?", |p| p.name());
        if t == id {
            format!("*{t}[{state}]*")
        } else {
            format!("{t}[{state}]")
        }
    };
    let ids: Vec<String> = before
        .iter()
        .skip(1)
        .rev()
        .chain(after.iter())
        .map(|&t| item(t))
        .collect();
    Ok((render(ids, o.reverse, o.vertical), ca || cb))
}

/// The items in the order of the work, joined by `>`, or `v` on a line of its own when vertical;
/// reversed: the order flips, `>` becomes `<` and `v` becomes `^`.
fn render(mut items: Vec<String>, reverse: bool, vertical: bool) -> String {
    if reverse {
        items.reverse();
    }
    match (vertical, reverse) {
        (false, false) => items.join(">"),
        (false, true) => items.join("<"),
        (true, false) => items.join("\nv\n"),
        (true, true) => items.join("\n^\n"),
    }
}

/// The flags of `tf chain`.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
struct Opts {
    full: bool,
    reverse: bool,
    vertical: bool,
}

const USAGE: &str = "usage: tf chain <task_id> [-f] [-r] [-v]";

/// `-f -r -v` or any of them in one block (`-vrf`); the rest is the id.
fn parse_args(args: &[String]) -> Result<(u64, Opts), ()> {
    let mut o = Opts::default();
    let mut id = None;
    for a in args {
        if a.len() > 1 && a.starts_with('-') {
            for c in a[1..].chars() {
                match c {
                    'f' => o.full = true,
                    'r' => o.reverse = true,
                    'v' => o.vertical = true,
                    _ => return Err(()),
                }
            }
        } else {
            match a.parse::<u64>() {
                Ok(n) if id.is_none() => id = Some(n),
                _ => return Err(()),
            }
        }
    }
    id.map(|id| (id, o)).ok_or(())
}

pub fn run(args: &[String]) -> ExitCode {
    let Ok((id, opts)) = parse_args(args) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let (_, doc) = match tfmd::load("chain") {
        Ok(x) => x,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    match chain_text(&doc, id, &opts) {
        Ok((text, cyclic)) => {
            println!("{text}");
            if cyclic {
                eprintln!("tf chain: the links of {id} make a cycle");
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("tf chain: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc() -> Document {
        Document::parse(
            "## ⬜ d\n`4`\\\n`<3`\n\n## ⬜ c\n`3`\\\n`<2`\n\n## 💤 b\n`2`\\\n`<1`\n\n## ✅ a\n`1`\n",
        )
    }

    fn text(id: u64, flags: &[&str]) -> String {
        let args: Vec<String> = flags.iter().map(|s| s.to_string()).collect();
        chain_text(&doc(), id, &parse_args(&args).unwrap().1)
            .unwrap()
            .0
    }

    #[test]
    fn one_line_marks_the_current_task() {
        assert_eq!(text(3, &["3"]), "2[backlog]>*3[todo]*>4[todo]");
        assert_eq!(text(4, &["4"]), "2[backlog]>3[todo]>*4[todo]*");
        assert_eq!(text(2, &["2"]), "*2[backlog]*>3[todo]>4[todo]");
    }

    #[test]
    fn full_shows_closed() {
        assert_eq!(
            text(3, &["-f", "3"]),
            "1[done]>2[backlog]>*3[todo]*>4[todo]"
        );
    }

    #[test]
    fn reverse_and_vertical() {
        assert_eq!(text(3, &["-r", "3"]), "4[todo]<*3[todo]*<2[backlog]");
        assert_eq!(
            text(4, &["-v", "4"]),
            "2[backlog]\nv\n3[todo]\nv\n*4[todo]*"
        );
        assert_eq!(
            text(4, &["-rv", "4"]),
            "*4[todo]*\n^\n3[todo]\n^\n2[backlog]"
        );
    }

    #[test]
    fn flags_in_one_block_or_apart() {
        let s = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let all = Opts {
            full: true,
            reverse: true,
            vertical: true,
        };
        assert_eq!(parse_args(&s(&["-vrf", "7"])).unwrap(), (7, all));
        assert_eq!(parse_args(&s(&["7", "-f", "-r", "-v"])).unwrap().1, all);
        assert_eq!(parse_args(&s(&["-fr", "7", "-v"])).unwrap().1, all);
        assert!(parse_args(&s(&["-x", "7"])).is_err());
        assert!(parse_args(&s(&["7", "8"])).is_err());
        assert!(parse_args(&s(&["-f"])).is_err());
    }

    #[test]
    fn unknown_id_fails() {
        assert!(chain_text(&doc(), 9, &Opts::default()).is_err());
    }
}
