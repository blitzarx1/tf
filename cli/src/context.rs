//! `tf context`: the headers of the tasks around the ones an agent works, level by level, from the
//! nearest to the farthest. An agent reads a level only when the one before was not enough, so each
//! level leaves out the rows of the levels before it: no row is read twice.

use crate::list;
use crate::tfmd::{
    self,
    graph::{Dir, Graph},
    parser::{Document, Task},
    Others,
};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

pub const USAGE: &str =
    "usage: tf context <task_id>... [--level cones|tags|project|all] [--limit N]
  The headers of the tasks around the given ones, in every status, as `tf list` prints them. Each
  level leaves out the rows of the levels before it: go to the next one only when you need more.
  cones    (default) the given tasks, with all they are blocked by and all they block, directly or
           through others, in the order of the work; then the tasks the given ones came from
           (`caused by`, the `^` chips) and the ones that came from them; tasks of other
           registered .tf included
  tags     the tasks of the nearest .tf that share a tag with the given ones, most shared first
  project  the rest of the nearest .tf
  all      the tasks of every other registered .tf
  --limit N  at most N rows; the rows it cuts are not in the next level either, raise it for them
  Then `tf list --full --id <id>` reads a task whose details you need, and
  `tf list --state all --search <text>` finds one by words.";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Level {
    Cones,
    Tags,
    Project,
    All,
}

fn parse(args: &[String]) -> Result<(Vec<u64>, Level, usize), String> {
    let (mut ids, mut level, mut limit) = (Vec::new(), None, usize::MAX);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == "--level" {
            let named = match it.next().map(String::as_str) {
                Some("cones") => Level::Cones,
                Some("tags") => Level::Tags,
                Some("project") => Level::Project,
                Some("all") => Level::All,
                _ => return Err("--level is cones, tags, project or all".into()),
            };
            if level.replace(named).is_some() {
                return Err("one --level at a time".into());
            }
        } else if a == "--limit" {
            let n = it.next().and_then(|n| n.parse().ok());
            limit = n.ok_or("--limit takes a number")?;
        } else {
            let id = a.parse().map_err(|_| format!("`{a}` is no task id"))?;
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
    }
    if ids.is_empty() {
        return Err("name the tasks".into());
    }
    Ok((ids, level.unwrap_or(Level::Cones), limit))
}

/// The ids of the level, in its order. `doc` is the nearest file, `all` holds the tasks of the
/// other registered files after its own.
fn ids_of(doc: &Document, all: &Document, ids: &[u64], level: Level) -> Vec<u64> {
    let g = Graph::new(all);
    let mut seen = HashSet::new();
    let mut cones = Vec::new();
    for &id in ids {
        let up = g.cone(id, Dir::BlockedBy, |_| true).0;
        let down = g.cone(id, Dir::Blocking, |_| true).0;
        // each cone has the task itself
        cones.extend(up.into_iter().chain(down).filter(|t| seen.insert(*t)));
    }
    // where the given tasks came from and what came from them: one step, for it leads to no work
    for &id in ids {
        let from = g.next(id, Dir::CausedBy).iter();
        let next = from.chain(g.next(id, Dir::Causes)).copied();
        cones.extend(next.filter(|t| seen.insert(*t)));
    }
    if level == Level::Cones {
        return cones;
    }
    let given = all
        .tasks
        .iter()
        .filter(|t| t.id.is_some_and(|i| ids.contains(&i)));
    let tags: HashSet<&String> = given.flat_map(|t| &t.tags).collect();
    let shared = |t: &&Task| t.tags.iter().filter(|g| tags.contains(g)).count();
    let mut near: Vec<&Task> = doc.tasks.iter().filter(|t| shared(t) > 0).collect();
    near.sort_by_key(|t| std::cmp::Reverse(shared(t)));
    let mut rest = |of: Vec<&Task>| -> Vec<u64> {
        let of = of.into_iter().filter_map(|t| t.id);
        of.filter(|t| seen.insert(*t)).collect()
    };
    let near = rest(near);
    if level == Level::Tags {
        return near;
    }
    let project = rest(doc.tasks.iter().collect());
    if level == Level::Project {
        return project;
    }
    rest(all.tasks.iter().collect())
}

/// The rows of the level; `path` is how the rows name the nearest file.
fn rows(
    doc: &Document,
    others: &Others,
    path: &Path,
    ids: &[u64],
    level: Level,
) -> Result<Vec<String>, String> {
    let all = others.with(doc);
    if let Some(id) = ids.iter().find(|id| all.find(**id).is_none()) {
        return Err(format!("no task with id {id}"));
    }
    let row = |id: u64| {
        let t = &all.tasks[all.find(id)?];
        let file = others.file.get(&id).map_or(path, PathBuf::as_path);
        Some(list::header(file, t, None))
    };
    let ids = ids_of(doc, &all, ids, level);
    Ok(ids.into_iter().filter_map(row).collect())
}

pub fn run(args: &[String]) -> ExitCode {
    let (ids, level, limit) = match parse(args) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("tf context: {e}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let said = tfmd::load_all("context", None).and_then(|(path, doc, others)| {
        let cwd = std::env::current_dir().map_err(|e| format!("tf context: {e}"))?;
        rows(&doc, &others, &list::relative(&cwd, &path), &ids, level)
            .map_err(|e| format!("tf context: {e}"))
    });
    match said {
        Ok(rows) => {
            rows.iter().take(limit).for_each(|r| println!("{r}"));
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // 1 <- 2 <- 3, 9 of another file blocks 1; 4 and 5 share tags with 2, 6 shares none
    const DOC: &str = "## [todo] c\n`3`\\\n`<2`\n\n## [todo] b\n`2` `x` `y`\\\n`<1`\n\n\
        ## [backlog] one tag\n`4` `y`\n\n## [done] two tags\n`5` `x` `y`\n\n## [done] a\n`1` `z`\\\n`<9`\n\n\
        ## [done] far\n`6` `z`\n";

    fn level(ids: &[u64], level: Level) -> Vec<u64> {
        let doc = Document::parse(DOC);
        let mut all = doc.clone();
        let other = "## [done] there\n`9`\n\n## [todo] lone\n`10` `x`\n";
        all.tasks.extend(Document::parse(other).tasks);
        ids_of(&doc, &all, ids, level)
    }

    #[test]
    fn each_level_adds_the_tasks_the_ones_before_it_left_out() {
        assert_eq!(level(&[2], Level::Cones), [9, 1, 2, 3]);
        // the tags of the given tasks only, not of their cones; the most shared first
        assert_eq!(level(&[2], Level::Tags), [5, 4]);
        assert_eq!(level(&[2], Level::Project), [6]);
        assert_eq!(level(&[2], Level::All), [10]);
        let mut all: Vec<u64> = [Level::Cones, Level::Tags, Level::Project, Level::All]
            .into_iter()
            .flat_map(|l| level(&[2], l))
            .collect();
        all.sort_unstable();
        assert_eq!(all, [1, 2, 3, 4, 5, 6, 9, 10]);
    }

    #[test]
    fn the_cones_of_several_tasks_are_one_list_with_each_task_once() {
        assert_eq!(level(&[3, 1], Level::Cones), [9, 1, 2, 3]);
        assert_eq!(level(&[6, 4], Level::Cones), [6, 4]);
        assert_eq!(level(&[6, 4], Level::Tags), [2, 5, 1]);
    }

    #[test]
    fn the_cones_end_with_where_the_tasks_came_from_and_what_came_from_them() {
        let doc = Document::parse(
            "## [done] a\n`1`\n\n## [todo] bug\n`2`\\\n`^1`\n\n## [todo] next\n`3`\\\n`^2` `<2`\n\n## [todo] far\n`4`\\\n`^1`\n",
        );
        let of = |id| ids_of(&doc, &doc, &[id], Level::Cones);
        // one step: 4 came from the cause of 2
        assert_eq!(of(2), [2, 3, 1]);
        assert_eq!(of(1), [1, 2, 4]);
    }

    #[test]
    fn the_arguments() {
        let p = |a: &[&str]| parse(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(
            p(&["1", "2", "1"]),
            Ok((vec![1, 2], Level::Cones, usize::MAX))
        );
        let tags = p(&["1", "--level", "tags", "--limit", "5"]);
        assert_eq!(tags, Ok((vec![1], Level::Tags, 5)));
        for bad in [&[][..], &["x"], &["1", "--level"], &["1", "--level", "x"]] {
            assert!(p(bad).is_err(), "{bad:?}");
        }
    }
}
