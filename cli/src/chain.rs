//! `tf chain <id> [-f]`: the chains of blocked-by and blocking tasks of a task.

use crate::tfmd::graph::{Dir, Graph};
use crate::tfmd::{self, parser::Document};
use std::process::ExitCode;

/// The two lines of the chain of `id`, and whether a cycle was met.
pub fn chain_lines(doc: &Document, id: u64, full: bool) -> Result<(String, bool), String> {
    if doc.find(id).is_none() {
        return Err(format!("no task with id {id}"));
    }
    let g = Graph::new(doc);
    let keep = |t: u64| full || g.pic(t).is_some_and(|p| p.is_open());
    let line = |dir, label: &str, sep: &str| {
        let (ids, cyclic) = g.chain(id, dir, keep);
        let ids: Vec<String> = ids.iter().map(u64::to_string).collect();
        (format!("{label}: {}", ids.join(sep)), cyclic)
    };
    let (a, ca) = line(Dir::BlockedBy, "blocked by chain", "<");
    let (b, cb) = line(Dir::Blocking, "blocking chain", ">");
    Ok((format!("{a}\n{b}"), ca || cb))
}

pub fn run(args: &[String]) -> ExitCode {
    let mut full = false;
    let mut id = None;
    for a in args {
        match a.as_str() {
            "-f" => full = true,
            s => match s.parse::<u64>() {
                Ok(n) if id.is_none() => id = Some(n),
                _ => {
                    eprintln!("usage: tf chain <task_id> [-f]");
                    return ExitCode::from(2);
                }
            },
        }
    }
    let Some(id) = id else {
        eprintln!("usage: tf chain <task_id> [-f]");
        return ExitCode::from(2);
    };
    let (_, doc) = match tfmd::load("chain") {
        Ok(x) => x,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    match chain_lines(&doc, id, full) {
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

    #[test]
    fn default_hides_closed_and_f_shows_them() {
        let d = Document::parse("## ⬜ c\n`3`\\\n`<2`\n\n## ⬜ b\n`2`\\\n`<1`\n\n## ✅ a\n`1`\n");
        assert_eq!(
            chain_lines(&d, 3, false).unwrap().0,
            "blocked by chain: 3<2\nblocking chain: 3"
        );
        assert_eq!(
            chain_lines(&d, 3, true).unwrap().0,
            "blocked by chain: 3<2<1\nblocking chain: 3"
        );
        assert!(chain_lines(&d, 9, false).is_err());
    }
}
