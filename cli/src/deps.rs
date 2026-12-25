//! `tf deps <id> [-f] [-r] [-v] [-t] [-H]`: the upper cone of a task, the tasks that block it
//! directly or through others, in the order of the work with the task last: `1[done]->*2[todo]*`.
//! `-r` is the lower cone, the tasks it blocks, with the task first. `-v` puts a task on each line
//! (`v` between), `-t` draws a tree (a column per level; with `-v` a task per line), `-f` includes
//! the closed tasks. `-H` is the human layout: titles, spaces around the arrow, spacer lines.
//! `--ref <ref>` reads `tf.md` from that git ref instead of the checkout. A link may name a task of
//! another registered `.tf`: the cone follows it, and such a task is printed with the home folder of
//! its `.tf` after an `@` (`1[done]@dev/app`).

use crate::index;
use crate::tfmd::graph::{Dir, Graph, Node};
use crate::tfmd::{self, parser::Document};
use std::process::ExitCode;

/// The flags of `tf deps`.
#[derive(Debug, Default, Clone, PartialEq)]
struct Opts {
    full: bool,
    reverse: bool,
    vertical: bool,
    tree: bool,
    human: bool,
    git_ref: Option<String>,
}

pub const USAGE: &str = "usage: tf deps <task_id> [-f] [-r] [-v] [-t] [-H] [--ref <ref>]
  prints the tasks that block a task, directly or through others, in the order of the work, the
  task last (`1[done]->*2[todo]*`); a task of another registered .tf has the home folder of its
  .tf after an `@` (`1[done]@dev/app`, relative to $HOME)
  -f        include the closed tasks
  -r        the lower cone instead: the tasks the task blocks, the task first
  -v        one task per line
  -t        draw a tree, a column per level (with -v a task per line)
  -H        the human layout: titles, spaces around the arrow, spacer lines
  --ref     read tf.md from that git ref instead of the checkout (the tasks of the other .tf are
            read from the disk)";

/// `-f -r -v -t -H`, `--human`, or the short ones in one block (`-vrf`); the rest is the id.
fn parse_args(args: &[String]) -> Result<(u64, Opts), ()> {
    let mut o = Opts::default();
    let mut id = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == "--human" {
            o.human = true;
        } else if a == "--ref" {
            o.git_ref = Some(it.next().ok_or(())?.clone());
        } else if let Some(r) = a.strip_prefix("--ref=") {
            o.git_ref = Some(r.to_string());
        } else if a.len() > 1 && a.starts_with('-') {
            for c in a[1..].chars() {
                match c {
                    'f' => o.full = true,
                    'r' => o.reverse = true,
                    'v' => o.vertical = true,
                    't' => o.tree = true,
                    'H' => o.human = true,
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

/// The cone of `id` as text, and whether a cycle was met.
#[cfg(test)]
fn deps_text(doc: &Document, id: u64, o: &Opts) -> Result<(String, bool), String> {
    deps_text_at(doc, id, o, &|_| None)
}

/// `deps_text` over a document that holds the tasks of other files too: `at` gives the home
/// folder of such a task, for its `@` mark.
fn deps_text_at(
    doc: &Document,
    id: u64,
    o: &Opts,
    at: &dyn Fn(u64) -> Option<String>,
) -> Result<(String, bool), String> {
    if doc.find(id).is_none() {
        return Err(format!("no task with id {id}"));
    }
    let g = Graph::new(doc);
    let keep = |t: u64| o.full || g.is_open(t);
    let dir = if o.reverse {
        Dir::Blocking
    } else {
        Dir::BlockedBy
    };
    let item = |t: u64| {
        let mut state = g.pic(t).map_or("?", |p| p.name()).to_string();
        if let Some(chip) = g.kind(t).chip() {
            state = format!("{state} {chip}");
        }
        let at = at(t).map_or(String::new(), |root| format!("@{root}"));
        if t == id {
            format!("*{t}[{state}]{at}*")
        } else {
            format!("{t}[{state}]{at}")
        }
    };
    let title = |t: u64| {
        if o.human {
            doc.find(t)
                .map_or(String::new(), |i| doc.tasks[i].title.clone())
        } else {
            String::new()
        }
    };
    if !o.tree {
        let (ids, cyclic) = g.cone(id, dir, keep);
        let rows: Vec<(String, String)> = ids.into_iter().map(|t| (item(t), title(t))).collect();
        let text = match (o.vertical, o.human) {
            (true, false) => rows
                .iter()
                .map(|r| r.0.as_str())
                .collect::<Vec<_>>()
                .join("\nv\n"),
            (true, true) => {
                let w = rows.iter().map(|r| r.0.chars().count()).max().unwrap_or(0);
                let lines: Vec<String> = rows.iter().map(|r| titled(&r.0, &r.1, w)).collect();
                lines.join("\nv\n")
            }
            (false, false) => rows
                .iter()
                .map(|r| r.0.as_str())
                .collect::<Vec<_>>()
                .join("->"),
            (false, true) => {
                let cells: Vec<String> = rows.iter().map(|r| titled(&r.0, &r.1, 0)).collect();
                cells.join(" -> ")
            }
        };
        return Ok((text, cyclic));
    }
    let (root, cyclic) = g.tree(id, dir, keep);
    // A task met again has its blockers drawn elsewhere: `...`.
    let label = |n: &Node| {
        if n.more {
            format!("{} ...", item(n.id))
        } else {
            item(n.id)
        }
    };
    let text = if o.vertical {
        // The first place of a task is above its repetitions, except when the drawing is flipped.
        let flipped = !o.reverse;
        vertical_tree(&root, &label, &title, flipped, o.human)
    } else {
        horizontal_tree(&root, &label, &title, !o.reverse, o.human)
    };
    Ok((text, cyclic))
}

/// `label`, padded to `width`, then the title after two spaces; no title, no padding.
fn titled(label: &str, title: &str, width: usize) -> String {
    if title.is_empty() {
        label.to_string()
    } else {
        let pad = width.saturating_sub(label.chars().count());
        format!("{label}{}  {title}", " ".repeat(pad))
    }
}

/// A task per line, the children under their task: `+-` and `|`. Flipped: the root at the bottom
/// and the lines in the opposite order. Human: a `|` line between the lines, and the titles in a
/// column.
fn vertical_tree(
    root: &Node,
    label: &dyn Fn(&Node) -> String,
    title: &dyn Fn(u64) -> String,
    flipped: bool,
    human: bool,
) -> String {
    struct Row {
        prefix: String,
        label: String,
        title: String,
    }
    fn kids(
        n: &Node,
        indent: &str,
        label: &dyn Fn(&Node) -> String,
        out: &mut Vec<(String, u64, String)>,
    ) {
        for (i, k) in n.kids.iter().enumerate() {
            let last = i + 1 == n.kids.len();
            out.push((format!("{indent}+- "), k.id, label(k)));
            kids(
                k,
                &format!("{indent}{}", if last { "   " } else { "|  " }),
                label,
                out,
            );
        }
    }
    let mut flat = vec![(String::new(), root.id, label(root))];
    kids(root, "", label, &mut flat);
    let mut rows: Vec<Row> = flat
        .into_iter()
        .map(|(prefix, id, label)| Row {
            prefix,
            label,
            title: title(id),
        })
        .collect();
    if flipped {
        rows.reverse();
    }
    let width = rows
        .iter()
        .map(|r| r.prefix.chars().count() + r.label.chars().count())
        .max()
        .unwrap_or(0);
    let mut lines = Vec::new();
    for (i, r) in rows.iter().enumerate() {
        if human && i > 0 {
            // The bar of the connector of the child's row, between it and the next row.
            let child = if flipped { &rows[i - 1] } else { r };
            let bar = &child.prefix[..child.prefix.len() - 3];
            lines.push(format!("{bar}|"));
        }
        let own = format!("{}{}", r.prefix, r.label);
        lines.push(if human {
            titled(&own, &r.title, width)
        } else {
            own
        });
    }
    lines.join("\n")
}

/// A column per level, the leaves one per line; a task stands on the line of its first child and
/// the other children on lines under it. `root_right`: the root is the last column.
fn horizontal_tree(
    root: &Node,
    label: &dyn Fn(&Node) -> String,
    title: &dyn Fn(u64) -> String,
    root_right: bool,
    human: bool,
) -> String {
    fn place(
        n: &Node,
        depth: usize,
        next: &mut usize,
        label: &dyn Fn(&Node) -> String,
        cells: &mut Vec<(usize, usize, String, u64)>,
    ) -> usize {
        let mut first = None;
        for k in &n.kids {
            let r = place(k, depth + 1, next, label, cells);
            first.get_or_insert(r);
        }
        let row = first.unwrap_or_else(|| {
            *next += 1;
            *next - 1
        });
        cells.push((row, depth, label(n), n.id));
        row
    }
    let mut cells = Vec::new();
    let mut rows = 0;
    place(root, 0, &mut rows, label, &mut cells);
    let depth = cells.iter().map(|c| c.1).max().unwrap_or(0);
    let col = |d: usize| if root_right { depth - d } else { d };
    let mut label_width = vec![0; depth + 1];
    for (_, d, l, _) in &cells {
        label_width[col(*d)] = label_width[col(*d)].max(l.chars().count());
    }
    let mut grid = vec![vec![String::new(); depth + 1]; rows];
    for (r, d, l, id) in cells {
        let w = if human { label_width[col(d)] } else { 0 };
        grid[r][col(d)] = if human { titled(&l, &title(id), w) } else { l };
    }
    let width: Vec<usize> = (0..=depth)
        .map(|c| {
            grid.iter()
                .map(|row| row[c].chars().count())
                .max()
                .unwrap_or(0)
        })
        .collect();
    let lines: Vec<String> = grid
        .iter()
        .map(|row| {
            let mut line = String::new();
            for c in 0..=depth {
                line.push_str(&format!("{:<w$}", row[c], w = width[c]));
                if c < depth {
                    // The arrow goes into the task on its right (root left), or out of the task
                    // on its left towards the root (root right).
                    let arrow = if root_right {
                        !row[c].is_empty()
                    } else {
                        !row[c + 1].is_empty()
                    };
                    line.push_str(if arrow { " -> " } else { "    " });
                }
            }
            line.trim_end().to_string()
        })
        .collect();
    lines.join("\n")
}

pub fn run(args: &[String]) -> ExitCode {
    let Ok((id, opts)) = parse_args(args) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let (_, doc, others) = match tfmd::load_all("deps", opts.git_ref.as_deref()) {
        Ok(x) => x,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let home = index::home();
    let at = |t: u64| others.root(t).map(|r| index::label(r, home.as_deref()));
    match deps_text_at(&others.with(&doc), id, &opts, &at) {
        Ok((text, cyclic)) => {
            println!("{text}");
            if cyclic {
                eprintln!("tf deps: the links of {id} make a cycle");
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("tf deps: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 1 is done; 2 (backlog) and 3 are blocked by 1; 4 is blocked by 2 and 3.
    fn doc() -> Document {
        Document::parse(
            "## [done] a\n`1`\n\n## [backlog] b\n`2`\\\n`<1`\n\n## [todo] c\n`3`\\\n`<1`\n\n## [todo] d\n`4`\\\n`<2` `<3`\n",
        )
    }

    fn text(flags: &str, id: u64) -> String {
        let args = [flags.to_string(), id.to_string()];
        let args: Vec<String> = args.into_iter().filter(|a| !a.is_empty()).collect();
        deps_text(&doc(), id, &parse_args(&args).unwrap().1)
            .unwrap()
            .0
    }

    #[test]
    fn ref_flag_forms() {
        let a = |v: &[&str]| parse_args(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(
            a(&["--ref", "main", "7"]).unwrap().1.git_ref.as_deref(),
            Some("main")
        );
        assert_eq!(
            a(&["7", "--ref=origin/main", "-f"])
                .unwrap()
                .1
                .git_ref
                .as_deref(),
            Some("origin/main")
        );
        assert_eq!(a(&["7"]).unwrap().1.git_ref, None);
        assert!(a(&["7", "--ref"]).is_err());
    }

    #[test]
    fn upper_cone_ends_with_the_task() {
        assert_eq!(text("", 4), "2[backlog]->3[todo]->*4[todo]*");
        assert_eq!(text("", 2), "*2[backlog]*");
        assert_eq!(text("-f", 4), "1[done]->2[backlog]->3[todo]->*4[todo]*");
    }

    #[test]
    fn r_is_the_lower_cone_with_the_task_first() {
        assert_eq!(text("-fr", 2), "*2[backlog]*->4[todo]");
        assert_eq!(text("-fr", 1), "*1[done]*->2[backlog]->3[todo]->4[todo]");
        assert_eq!(text("-r", 3), "*3[todo]*->4[todo]");
    }

    #[test]
    fn vertical_line() {
        assert_eq!(text("-v", 2), "*2[backlog]*");
        assert_eq!(
            text("-fv", 4),
            "1[done]\nv\n2[backlog]\nv\n3[todo]\nv\n*4[todo]*"
        );
        assert_eq!(text("-rv", 3), "*3[todo]*\nv\n4[todo]");
    }

    #[test]
    fn horizontal_tree() {
        assert_eq!(
            text("-frt", 1),
            "*1[done]* -> 2[backlog] -> 4[todo]\n          -> 3[todo]    -> 4[todo]"
        );
        assert_eq!(
            text("-ft", 4),
            "1[done] -> 2[backlog] -> *4[todo]*\n1[done] -> 3[todo]    ->"
        );
    }

    #[test]
    fn vertical_tree() {
        assert_eq!(
            text("-frtv", 1),
            "*1[done]*\n+- 2[backlog]\n|  +- 4[todo]\n+- 3[todo]\n   +- 4[todo]"
        );
        assert_eq!(
            text("-ftv", 4),
            "   +- 1[done]\n+- 3[todo]\n|  +- 1[done]\n+- 2[backlog]\n*4[todo]*"
        );
    }

    /// 1 is blocked by 2 and 3, both blocked by 4, which is blocked by 5.
    fn diamond() -> Document {
        Document::parse(
            "## [todo] pick the database\n`5`\n\n## [todo] design the schema\n`4`\\\n`<5`\n\n## [todo] ship the ui\n`3`\\\n`<4`\n\n## [todo] ship the api\n`2`\\\n`<4`\n\n## [backlog] release the new login\n`1`\\\n`<2` `<3`\n",
        )
    }

    fn human(flags: &str, id: u64) -> String {
        let args = [flags.to_string(), id.to_string()];
        deps_text(&diamond(), id, &parse_args(&args).unwrap().1)
            .unwrap()
            .0
    }

    #[test]
    fn a_repeat_has_dots_only_with_blockers() {
        assert_eq!(
            human("-t", 1),
            "5[todo] -> 4[todo]     -> 2[todo] -> *1[backlog]*\n           4[todo] ... -> 3[todo] ->"
        );
        // Blockers filtered out: the repeat looks like a leaf.
        let d = Document::parse("## [done] a\n`1`\n\n## [todo] b\n`2`\\\n`<1`\n\n## [todo] c\n`3`\\\n`<1`\n\n## [todo] d\n`4`\\\n`<2` `<3`\n");
        assert_eq!(
            deps_text(&d, 4, &parse_args(&["-tv".into(), "4".into()]).unwrap().1)
                .unwrap()
                .0,
            "+- 3[todo]\n+- 2[todo]\n*4[todo]*"
        );
    }

    #[test]
    fn human_layout() {
        assert_eq!(
            human("-H", 1),
            "5[todo]  pick the database -> 4[todo]  design the schema -> 2[todo]  ship the api -> 3[todo]  ship the ui -> *1[backlog]*  release the new login"
        );
        assert_eq!(
            human("-vH", 4),
            "5[todo]    pick the database\nv\n*4[todo]*  design the schema"
        );
        assert_eq!(
            human("-tH", 4),
            "5[todo]  pick the database -> *4[todo]*  design the schema"
        );
        assert_eq!(
            human("-tvH", 1),
            "   +- 4[todo] ...  design the schema\n   |\n+- 3[todo]         ship the ui\n|\n|     +- 5[todo]   pick the database\n|     |\n|  +- 4[todo]      design the schema\n|  |\n+- 2[todo]         ship the api\n|\n*1[backlog]*       release the new login"
        );
        assert_eq!(
            human("-rtvH", 5),
            "*5[todo]*            pick the database\n|\n+- 4[todo]           design the schema\n   |\n   +- 3[todo]        ship the ui\n   |  |\n   |  +- 1[backlog]  release the new login\n   |\n   +- 2[todo]        ship the api\n      |\n      +- 1[backlog]  release the new login"
        );
    }

    #[test]
    fn flags_in_one_block_or_apart() {
        let s = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let all = Opts {
            full: true,
            reverse: true,
            vertical: true,
            tree: true,
            human: true,
            git_ref: None,
        };
        assert_eq!(parse_args(&s(&["-vrftH", "7"])).unwrap(), (7, all.clone()));
        assert_eq!(
            parse_args(&s(&["7", "-f", "-r", "-v", "-t", "--human"]))
                .unwrap()
                .1,
            all
        );
        assert_eq!(parse_args(&s(&["-fr", "7", "-vtH"])).unwrap().1, all);
        assert!(parse_args(&s(&["-x", "7"])).is_err());
        assert!(parse_args(&s(&["7", "8"])).is_err());
        assert!(parse_args(&s(&["-f"])).is_err());
    }

    #[test]
    fn unknown_id_and_cycle() {
        assert!(deps_text(&doc(), 9, &Opts::default()).is_err());
        let d = Document::parse("## [todo] a\n`1`\\\n`<2`\n\n## [todo] b\n`2`\\\n`<1`\n");
        assert!(deps_text(&d, 1, &Opts::default()).unwrap().1);
    }

    #[test]
    fn a_missing_state_is_a_question_mark() {
        let d = Document::parse("## [todo] a\n`1`\n");
        assert_eq!(deps_text(&d, 1, &Opts::default()).unwrap().0, "*1[todo]*");
    }
}
