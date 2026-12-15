//! The graph of links. A link needs to be written on one side only: `<A` on B and `>B` on A are
//! the same edge, so the graph is the union of both.

use super::parser::{Document, Pic};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir {
    /// Follow the tasks a task is blocked by.
    BlockedBy,
    /// Follow the tasks a task blocks.
    Blocking,
}

pub struct Graph {
    blocked_by: HashMap<u64, Vec<u64>>,
    blocking: HashMap<u64, Vec<u64>>,
    pics: HashMap<u64, Pic>,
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
        let mut g = Graph { blocked_by: HashMap::new(), blocking: HashMap::new(), pics: HashMap::new() };
        // Own chips first, so that the order of the chips of a task is kept.
        for t in &doc.tasks {
            let Some(id) = t.id else { continue };
            if let Some(p) = t.pic {
                g.pics.insert(id, p);
            }
            for &b in t.blocked_by.iter().filter(|b| ids.contains(b)) {
                push(&mut g.blocked_by, id, b);
            }
            for &n in t.blocking.iter().filter(|n| ids.contains(n)) {
                push(&mut g.blocking, id, n);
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
        };
        map.get(&id).map_or(&[], Vec::as_slice)
    }

    pub fn pic(&self, id: u64) -> Option<Pic> {
        self.pics.get(&id).copied()
    }

    /// The chain from `start`: `start` first, then depth first in the order of the links, each
    /// task once. A task that `keep` rejects is skipped with everything behind it. The flag says
    /// that the chain leads back to `start`.
    pub fn chain(&self, start: u64, dir: Dir, keep: impl Fn(u64) -> bool) -> (Vec<u64>, bool) {
        let mut out = vec![start];
        let mut seen = HashSet::from([start]);
        let mut cyclic = false;
        let mut stack: Vec<u64> = self.next(start, dir).iter().rev().copied().collect();
        while let Some(id) = stack.pop() {
            if id == start {
                cyclic = true;
            }
            if !seen.insert(id) || !keep(id) {
                continue;
            }
            out.push(id);
            stack.extend(self.next(id, dir).iter().rev());
        }
        (out, cyclic)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc() -> Document {
        // 3 is blocked by 2 (written on 3), 2 is blocked by 1 (written on 1 as `>2`), 1 is done.
        Document::parse(
            "## ⬜ c\n`3`\\\n`<2`\n\n## ⬜ b\n`2`\n\n## ✅ a\n`1`\\\n`>2`\n",
        )
    }

    #[test]
    fn one_side_is_enough() {
        let g = Graph::new(&doc());
        assert_eq!(g.next(2, Dir::BlockedBy), [1]);
        assert_eq!(g.next(2, Dir::Blocking), [3]);
        assert_eq!(g.chain(3, Dir::BlockedBy, |_| true).0, [3, 2, 1]);
        assert_eq!(g.chain(1, Dir::Blocking, |_| true).0, [1, 2, 3]);
    }

    #[test]
    fn filter_stops_the_chain() {
        let d = doc();
        let g = Graph::new(&d);
        let open = |id| g.pic(id).is_some_and(Pic::is_open);
        assert_eq!(g.chain(3, Dir::BlockedBy, open).0, [3, 2]);
    }

    #[test]
    fn cycle_is_flagged() {
        let d = Document::parse("## ⬜ a\n`1`\\\n`<2`\n\n## ⬜ b\n`2`\\\n`<1`\n");
        let g = Graph::new(&d);
        let (c, cyc) = g.chain(1, Dir::BlockedBy, |_| true);
        assert_eq!(c, [1, 2]);
        assert!(cyc);
    }
}
