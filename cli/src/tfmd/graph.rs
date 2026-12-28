//! The graph of links. A link needs to be written on one side only: `<A` on B and `>B` on A are
//! the same edge, so the graph is the union of both. A `^A` on B says where B came from: it is kept
//! apart, and no order of the work follows it.

use super::parser::{Document, Kind, Pic};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir {
    /// Follow the tasks a task is blocked by.
    BlockedBy,
    /// Follow the tasks a task blocks.
    Blocking,
    /// The tasks a task came from (`^`): no order, nothing waits for them.
    CausedBy,
    /// The tasks that came from a task.
    Causes,
}

pub struct Graph {
    blocked_by: HashMap<u64, Vec<u64>>,
    blocking: HashMap<u64, Vec<u64>>,
    caused_by: HashMap<u64, Vec<u64>>,
    causes: HashMap<u64, Vec<u64>>,
    pics: HashMap<u64, Pic>,
    kinds: HashMap<u64, Kind>,
    /// The tasks that hold back the ones they block (`Task::is_open`).
    open: HashSet<u64>,
}

fn push(map: &mut HashMap<u64, Vec<u64>>, key: u64, value: u64) {
    let v = map.entry(key).or_default();
    if !v.contains(&value) {
        v.push(value);
    }
}

impl Graph {
    /// Chips that name an id not in the file are skipped.
    pub fn new(doc: &Document) -> Graph {
        let ids: HashSet<u64> = doc.tasks.iter().filter_map(|t| t.id).collect();
        let mut g = Graph {
            blocked_by: HashMap::new(),
            blocking: HashMap::new(),
            caused_by: HashMap::new(),
            causes: HashMap::new(),
            pics: HashMap::new(),
            kinds: HashMap::new(),
            open: HashSet::new(),
        };
        // Own chips first, so that the order of the chips of a task is kept.
        for t in &doc.tasks {
            let Some(id) = t.id else { continue };
            if let Some(p) = t.pic {
                g.pics.insert(id, p);
            }
            g.kinds.insert(id, t.kind);
            if t.is_open() {
                g.open.insert(id);
            }
            for &b in t.blocked_by.iter().filter(|b| ids.contains(b)) {
                push(&mut g.blocked_by, id, b);
            }
            for &n in t.blocking.iter().filter(|n| ids.contains(n)) {
                push(&mut g.blocking, id, n);
            }
            for &c in t.causes.iter().filter(|c| ids.contains(c)) {
                push(&mut g.caused_by, id, c);
                push(&mut g.causes, c, id);
            }
        }
        for t in &doc.tasks {
            let Some(id) = t.id else { continue };
            for &b in t.blocked_by.iter().filter(|b| ids.contains(b)) {
                push(&mut g.blocking, b, id);
            }
            for &n in t.blocking.iter().filter(|n| ids.contains(n)) {
                push(&mut g.blocked_by, n, id);
            }
        }
        g
    }

    pub fn next(&self, id: u64, dir: Dir) -> &[u64] {
        let map = match dir {
            Dir::BlockedBy => &self.blocked_by,
            Dir::Blocking => &self.blocking,
            Dir::CausedBy => &self.caused_by,
            Dir::Causes => &self.causes,
        };
        map.get(&id).map_or(&[], Vec::as_slice)
    }

    pub fn pic(&self, id: u64) -> Option<Pic> {
        self.pics.get(&id).copied()
    }

    pub fn kind(&self, id: u64) -> Kind {
        self.kinds.get(&id).copied().unwrap_or_default()
    }

    /// Whether the task holds back the ones it blocks (`Task::is_open`).
    pub fn is_open(&self, id: u64) -> bool {
        self.open.contains(&id)
    }

    /// The cone of `start` in the order of the work, `start` included. `BlockedBy` is the upper
    /// cone (the tasks that block it), everything after all that block it and `start` last;
    /// `Blocking` is the lower cone (the tasks it blocks), `start` first and each task after all
    /// the tasks that block it. Siblings keep the order of the chips, each task is once. A task
    /// that `keep` rejects is skipped with everything behind it. The flag says that the cone
    /// leads back to `start`.
    pub fn cone(&self, start: u64, dir: Dir, keep: impl Fn(u64) -> bool) -> (Vec<u64>, bool) {
        // Post-order: a task after everything behind it. For the lower cone the children are
        // taken backwards and the result is reversed, which keeps the chip order of the siblings.
        let kids = |id: u64| {
            let mut v = self.next(id, dir).to_vec();
            if dir == Dir::Blocking {
                v.reverse();
            }
            v
        };
        let mut out = Vec::new();
        let mut seen = HashSet::from([start]);
        let mut cyclic = false;
        let mut stack = vec![(start, kids(start), 0usize)];
        while let Some(top) = stack.last_mut() {
            if let Some(&c) = top.1.get(top.2) {
                top.2 += 1;
                if c == start {
                    cyclic = true;
                } else if seen.insert(c) && keep(c) {
                    stack.push((c, kids(c), 0));
                }
            } else {
                out.push(top.0);
                stack.pop();
            }
        }
        if dir == Dir::Blocking {
            out.reverse();
        }
        (out, cyclic)
    }

    /// The cone of `start` as a tree: the children of a task are the tasks behind it. A task met
    /// again is a leaf marked `again`, its subtree stands where it was met first.
    pub fn tree(&self, start: u64, dir: Dir, keep: impl Fn(u64) -> bool) -> (Node, bool) {
        fn go(
            g: &Graph,
            id: u64,
            start: u64,
            dir: Dir,
            keep: &dyn Fn(u64) -> bool,
            seen: &mut HashSet<u64>,
            cyclic: &mut bool,
        ) -> Node {
            let mut kids = Vec::new();
            for &c in g.next(id, dir) {
                if c == start {
                    *cyclic = true;
                } else if !keep(c) {
                } else if seen.insert(c) {
                    kids.push(go(g, c, start, dir, keep, seen, cyclic));
                } else {
                    let more = g.next(c, dir).iter().any(|&k| k != start && keep(k));
                    kids.push(Node {
                        id: c,
                        again: true,
                        more,
                        kids: Vec::new(),
                    });
                }
            }
            Node {
                id,
                again: false,
                more: false,
                kids,
            }
        }
        let mut seen = HashSet::from([start]);
        let mut cyclic = false;
        let root = go(self, start, start, dir, &keep, &mut seen, &mut cyclic);
        (root, cyclic)
    }
}

/// A task of a tree of a cone.
#[derive(Debug, PartialEq)]
pub struct Node {
    pub id: u64,
    pub again: bool,
    /// A task met again that has blockers (kept by the filter), drawn where it was met first.
    pub more: bool,
    pub kids: Vec<Node>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc() -> Document {
        // 3 is blocked by 2 (written on 3), 2 is blocked by 1 (written on 1 as `>2`), 1 is done.
        Document::parse(
            "## [todo] c\n`3`\\\n`<2`\n\n## [todo] b\n`2`\n\n## [done] a\n`1`\\\n`>2`\n",
        )
    }

    fn diamond() -> Document {
        // 4 is blocked by 2 and 3, both blocked by 1.
        Document::parse(
            "## [todo] a\n`1`\n\n## [todo] b\n`2`\\\n`<1`\n\n## [todo] c\n`3`\\\n`<1`\n\n## [todo] d\n`4`\\\n`<2` `<3`\n",
        )
    }

    #[test]
    fn one_side_is_enough() {
        let g = Graph::new(&doc());
        assert_eq!(g.next(2, Dir::BlockedBy), [1]);
        assert_eq!(g.next(2, Dir::Blocking), [3]);
        assert_eq!(g.cone(3, Dir::BlockedBy, |_| true).0, [1, 2, 3]);
        assert_eq!(g.cone(1, Dir::Blocking, |_| true).0, [1, 2, 3]);
    }

    #[test]
    fn upper_cone_is_a_valid_order_on_a_diamond() {
        let d = diamond();
        let g = Graph::new(&d);
        assert_eq!(g.cone(4, Dir::BlockedBy, |_| true).0, [1, 2, 3, 4]);
        assert_eq!(g.cone(1, Dir::Blocking, |_| true).0, [1, 2, 3, 4]);
    }

    #[test]
    fn a_blocker_of_a_blocker_comes_first() {
        // 1 is blocked by 2 and 3 (in this order), and 3 is blocked by 2: the order is 2, 3, 1.
        let d = Document::parse(
            "## [todo] a\n`1`\\\n`<2` `<3`\n\n## [todo] c\n`3`\\\n`<2`\n\n## [todo] b\n`2`\n",
        );
        let g = Graph::new(&d);
        assert_eq!(g.cone(1, Dir::BlockedBy, |_| true).0, [2, 3, 1]);
    }

    #[test]
    fn tree_marks_a_task_met_again() {
        let d = diamond();
        let g = Graph::new(&d);
        let (t, cyc) = g.tree(1, Dir::Blocking, |_| true);
        assert!(!cyc);
        assert_eq!(t.kids.len(), 2);
        assert_eq!(t.kids[0].id, 2);
        assert_eq!(
            t.kids[0].kids,
            [Node {
                id: 4,
                again: false,
                more: false,
                kids: vec![]
            }]
        );
        assert_eq!(
            t.kids[1].kids,
            [Node {
                id: 4,
                again: true,
                more: false,
                kids: vec![]
            }]
        );
    }

    #[test]
    fn filter_stops_the_cone() {
        let d = doc();
        let g = Graph::new(&d);
        let open = |id| g.is_open(id);
        assert_eq!(g.cone(3, Dir::BlockedBy, open).0, [2, 3]);
    }

    #[test]
    fn a_cause_is_kept_apart_and_orders_nothing() {
        // the question 2 came from 1 and unblocks it: both ways, and no cycle
        let d = Document::parse(
            "## [todo] a\n`1`\\\n`<2`\n\n## [todo] q\n`2`\\\n`^1` `^9`\n\n## [todo] bug\n`3`\\\n`^1`\n",
        );
        let g = Graph::new(&d);
        assert_eq!(g.next(2, Dir::CausedBy), [1]);
        assert_eq!(g.next(1, Dir::Causes), [2, 3]);
        assert_eq!(g.cone(1, Dir::BlockedBy, |_| true), (vec![2, 1], false));
        assert_eq!(g.cone(1, Dir::Blocking, |_| true), (vec![1], false));
        assert_eq!(g.cone(3, Dir::BlockedBy, |_| true), (vec![3], false));
    }

    #[test]
    fn cycle_is_flagged() {
        let d = Document::parse("## [todo] a\n`1`\\\n`<2`\n\n## [todo] b\n`2`\\\n`<1`\n");
        let g = Graph::new(&d);
        let (c, cyc) = g.cone(1, Dir::BlockedBy, |_| true);
        assert_eq!(c, [2, 1]);
        assert!(cyc);
        assert!(g.tree(1, Dir::BlockedBy, |_| true).1);
    }
}
