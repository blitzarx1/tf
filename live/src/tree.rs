//! The redraw of one tree of the tree view: the layered layout of the tasks of a single tree, and
//! the shift of the other trees that its new size pushes into. Pure functions on two axes, `along`
//! (the levels, left to right: a blocker stands before the task it blocks; x on the page) and
//! `across` (inside a level; y on the page). The same input gives the same places.

use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap};

/// The level and the slot of every task of one tree. The level is the longest chain of blockers
/// before the task. The slot is the place across: the mean slot of the blockers, pushed down to
/// stay clear of the card before it in its level. Cards with a `prior` place across keep their
/// order, the others come after them by id.
pub fn layers(
    ids: &[u64],
    edges: &[(u64, u64)],
    prior: &HashMap<u64, f32>,
) -> BTreeMap<u64, (usize, f32)> {
    let edges = within(ids, edges);
    slots(&levels(ids, &edges), &edges, prior)
}

/// As `layers`, but a task goes to the last level that is still before everything it blocks: a
/// blocker with a short chain before it stands beside what it blocks, not at the start of the tree.
pub fn close_layers(
    ids: &[u64],
    edges: &[(u64, u64)],
    prior: &HashMap<u64, f32>,
) -> BTreeMap<u64, (usize, f32)> {
    let edges = within(ids, edges);
    let mut level = levels(ids, &edges);
    // from the last level back: what a task blocks has its place before the task gets one
    let mut order: Vec<u64> = ids.to_vec();
    order.sort_by_key(|id| Reverse((level[id], *id)));
    for id in order {
        let after = edges.iter().filter(|(a, _)| *a == id);
        if let Some(first) = after.map(|(_, b)| level[b]).min() {
            // in a cycle a task may stand after what it blocks: it stays
            let close = first.saturating_sub(1).max(level[&id]);
            level.insert(id, close);
        }
    }
    slots(&level, &edges, prior)
}

/// The links between two of the tasks `ids`.
fn within(ids: &[u64], edges: &[(u64, u64)]) -> Vec<(u64, u64)> {
    let own = |(a, b): &&(u64, u64)| a != b && ids.contains(a) && ids.contains(b);
    edges.iter().filter(own).copied().collect()
}

/// The longest chain of blockers before each task.
fn levels(ids: &[u64], edges: &[(u64, u64)]) -> BTreeMap<u64, usize> {
    let mut level: BTreeMap<u64, usize> = ids.iter().map(|id| (*id, 0)).collect();
    // a cycle cannot be worked, but it must not hang the page: the passes are bounded
    for _ in 0..ids.len() {
        let mut moved = false;
        for (a, b) in edges {
            let want = level[a] + 1;
            if level[b] < want && want < ids.len() {
                level.insert(*b, want);
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }
    level
}

/// The slot of every task across, in its level.
fn slots(
    level: &BTreeMap<u64, usize>,
    edges: &[(u64, u64)],
    prior: &HashMap<u64, f32>,
) -> BTreeMap<u64, (usize, f32)> {
    let depth = level.values().copied().max().map_or(0, |d| d + 1);
    let mut out: BTreeMap<u64, (usize, f32)> = BTreeMap::new();
    for l in 0..depth {
        let mut row: Vec<(f32, f32, u64)> = level
            .iter()
            .filter(|(_, v)| **v == l)
            .map(|(id, _)| {
                let above: Vec<f32> = edges
                    .iter()
                    .filter(|(a, b)| b == id && out.contains_key(a))
                    .map(|(a, _)| out[a].1)
                    .collect();
                let bary = if above.is_empty() {
                    f32::MAX
                } else {
                    above.iter().sum::<f32>() / above.len() as f32
                };
                (bary, prior.get(id).copied().unwrap_or(f32::MAX), *id)
            })
            .collect();
        row.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let mut floor = 0.0_f32;
        for (i, (bary, _, id)) in row.iter().enumerate() {
            let want = if *bary == f32::MAX { floor } else { *bary };
            let slot = if i == 0 {
                want.max(0.0)
            } else {
                want.max(floor)
            };
            out.insert(*id, (l, slot));
            floor = slot + 1.0;
        }
    }
    out
}

/// The extent of a tree: `along` and `across` ranges.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Extent {
    pub along: (f32, f32),
    pub across: (f32, f32),
}

impl Extent {
    fn meets(&self, o: &Extent, gap: f32) -> bool {
        let cut = |a: (f32, f32), b: (f32, f32)| a.0 < b.1 + gap && b.0 < a.1 + gap;
        cut(self.along, o.along) && cut(self.across, o.across)
    }
}

/// A tree in the picture: its key, the project it is of, the root that orders it there
/// (`model::Tree`) and where it is.
#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub key: u64,
    pub project: String,
    pub root: u64,
    pub extent: Extent,
}

/// Two trees that start closer than this start at the same place: the kept places are rounded.
const SAME_PLACE: f32 = 0.5;

/// The gaps across between two trees: of one project, and of two.
#[derive(Debug, Clone, Copy)]
pub struct Gaps {
    pub same: f32,
    pub other: f32,
}

/// How far the other trees move across to make room for the tree `fixed`, by the key of each tree.
/// A tree that does not meet anything stays; the others, in the order of their place across, go
/// past what they meet. Nothing else moves: two trees that stay may be closer than the gap of two
/// projects, as the owner left them. That the trees of a project stand together is up to `group`.
pub fn clear(fixed: &Block, others: &[Block], gaps: Gaps) -> BTreeMap<u64, f32> {
    let mut order: Vec<&Block> = others.iter().collect();
    order.sort_by(|a, b| in_order(a, b));
    // what is placed, and whether it moved: the fixed tree counts as moved, it is what changed
    let mut placed = vec![(fixed.extent, fixed.project.as_str(), true)];
    let mut shifts = BTreeMap::new();
    for Block {
        key,
        project,
        extent,
        ..
    } in order
    {
        let mut shift = 0.0_f32;
        loop {
            let at = Extent {
                along: extent.along,
                across: (extent.across.0 + shift, extent.across.1 + shift),
            };
            let gap = |p: &(Extent, &str, bool)| {
                if p.1 != project && (p.2 || shift != 0.0) {
                    gaps.other
                } else {
                    gaps.same
                }
            };
            match placed.iter().find(|p| p.0.meets(&at, gap(p))) {
                Some(p) => {
                    let wide = if p.1 != project {
                        gaps.other
                    } else {
                        gaps.same
                    };
                    shift = p.0.across.1 + wide - extent.across.0;
                }
                None => {
                    placed.push((at, project, shift != 0.0));
                    break;
                }
            }
        }
        if shift != 0.0 {
            shifts.insert(*key, shift);
        }
    }
    shifts
}

/// How far each tree moves across so that the trees of a project stand together, the one with the
/// newest root first, by the key of the tree. When they do already nothing moves. Else the projects
/// go one under the other, in the order of their first tree across; inside a project each tree goes
/// to the first free place that is not before the tree it follows. The picture starts at `top`, or
/// where its first tree does.
pub fn group(trees: &[Block], top: Option<f32>, gaps: Gaps) -> BTreeMap<u64, f32> {
    let runs = project_areas(trees.to_vec());
    // the projects in the order of their first tree
    let mut projects: Vec<&str> = Vec::new();
    for (project, _) in &runs {
        if !projects.contains(&project.as_str()) {
            projects.push(project);
        }
    }
    let projects: Vec<Vec<&Block>> = projects
        .into_iter()
        .map(|project| {
            let mut own: Vec<&Block> = trees.iter().filter(|t| t.project == project).collect();
            own.sort_by_key(|t| (Reverse(t.root), t.key));
            own
        })
        .collect();
    let start = |t: &Block| t.extent.across.0;
    let sorted = |own: &Vec<&Block>| {
        own.windows(2)
            .all(|w| start(w[0]) <= start(w[1]) + SAME_PLACE)
    };
    let mut shifts = BTreeMap::new();
    if projects.len() == runs.len() && projects.iter().all(sorted) {
        return shifts;
    }
    let mut from = top.unwrap_or(runs[0].1.across.0);
    for own in projects {
        let mut placed: Vec<Extent> = Vec::new();
        for t in own {
            let size = t.extent.across.1 - t.extent.across.0;
            let mut start = placed.last().map_or(from, |p| p.across.0);
            let at = loop {
                let at = Extent {
                    along: t.extent.along,
                    across: (start, start + size),
                };
                match placed.iter().find(|p| p.meets(&at, gaps.same)) {
                    Some(p) => start = p.across.1 + gaps.same,
                    None => break at,
                }
            };
            placed.push(at);
            if start != t.extent.across.0 {
                shifts.insert(t.key, start - t.extent.across.0);
            }
        }
        from = placed.iter().map(|p| p.across.1).fold(from, f32::max) + gaps.other;
    }
    shifts
}

/// The order of two trees across.
fn in_order(a: &Block, b: &Block) -> std::cmp::Ordering {
    let (a, b) = ((a.extent.across.0, a.key), (b.extent.across.0, b.key));
    a.partial_cmp(&b).unwrap_or(std::cmp::Ordering::Equal)
}

/// The areas of the projects: the trees in the order of their place across, and one area for every
/// run of trees of the same project. Of the whole picture that is one area for each (`group`); a
/// filter leaves parts of trees, where a project may have several.
pub fn project_areas(mut trees: Vec<Block>) -> Vec<(String, Extent)> {
    trees.sort_by(in_order);
    let mut out: Vec<(String, Extent)> = Vec::new();
    for t in trees {
        match out.last_mut() {
            Some((project, e)) if *project == t.project => {
                let join = |a: (f32, f32), b: (f32, f32)| (a.0.min(b.0), a.1.max(b.1));
                e.along = join(e.along, t.extent.along);
                e.across = join(e.across, t.extent.across);
            }
            _ => out.push((t.project, t.extent)),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blocker_stands_before_the_task_it_blocks_and_a_child_under_its_blockers() {
        // 1 and 2 block 3, 3 blocks 4; 1 also blocks 5
        let ids = [1, 2, 3, 4, 5];
        let edges = [(1, 3), (2, 3), (3, 4), (1, 5)];
        let l = layers(&ids, &edges, &HashMap::new());
        assert_eq!(
            (l[&1].0, l[&2].0, l[&3].0, l[&4].0, l[&5].0),
            (0, 0, 1, 2, 1)
        );
        assert_eq!((l[&1].1, l[&2].1), (0.0, 1.0));
        // ordered by the mean slot of the blockers (5: 0, 3: 0.5), the next card stays clear
        assert_eq!((l[&5].1, l[&3].1), (0.0, 1.0));
        assert_eq!(l[&4].1, 1.0);
    }

    #[test]
    fn the_same_input_gives_the_same_layers_and_the_kept_order_wins_over_the_id() {
        let ids = [1, 2, 3];
        let edges = [(1, 2), (1, 3)];
        let a = layers(&ids, &edges, &HashMap::new());
        assert_eq!(a, layers(&ids, &edges, &HashMap::new()));
        // 3 stood above 2 in the kept layout
        let prior = HashMap::from([(3, 0.0), (2, 100.0)]);
        let b = layers(&ids, &edges, &prior);
        // both have the same blocker: the tie is the kept place, so 3 is first
        assert!(b[&3].1 < b[&2].1);
    }

    #[test]
    fn a_cycle_does_not_hang() {
        let l = layers(&[1, 2], &[(1, 2), (2, 1)], &HashMap::new());
        assert_eq!(l.len(), 2);
    }

    fn ext(a: (f32, f32), c: (f32, f32)) -> Extent {
        Extent {
            along: a,
            across: c,
        }
    }

    const GAPS: Gaps = Gaps {
        same: 40.0,
        other: 80.0,
    };

    fn block(key: u64, project: &str, extent: Extent) -> Block {
        Block {
            key,
            project: project.into(),
            // the smaller the key, the newer the tree
            root: 100 - key,
            extent,
        }
    }

    #[test]
    fn a_pushed_tree_keeps_more_room_to_another_project_and_the_rest_stays() {
        let row = |from: f32| ext((0.0, 100.0), (from, from + 100.0));
        let fixed = block(1, "a", row(0.0));
        // `b` meets the tree that changed; the two far ones are close to each other, and stay
        let others = [
            block(2, "b", row(140.0)),
            block(3, "c", row(1000.0)),
            block(4, "d", row(1140.0)),
        ];
        let s = clear(&fixed, &others, GAPS);
        assert_eq!(s, BTreeMap::from([(2, 40.0)]));
    }

    #[test]
    fn a_project_has_one_area_for_every_run_of_its_trees() {
        let row = |from: f32, to: f32| ext((0.0, to), (from, from + 100.0));
        let areas = project_areas(vec![
            block(3, "b", row(400.0, 100.0)),
            block(1, "a", row(0.0, 100.0)),
            block(2, "a", row(200.0, 300.0)),
            block(4, "a", row(600.0, 100.0)),
        ]);
        let want = [
            ("a".to_string(), ext((0.0, 300.0), (0.0, 300.0))),
            ("b".to_string(), row(400.0, 100.0)),
            ("a".to_string(), row(600.0, 100.0)),
        ];
        assert_eq!(areas, want);
    }

    #[test]
    fn the_trees_of_a_project_go_together_and_a_grouped_picture_stays() {
        let row = |from: f32, to: f32| ext((0.0, 100.0), (from, to));
        let mut trees = vec![
            block(1, "tf", row(0.0, 300.0)),
            block(2, "swaps", row(400.0, 500.0)),
            block(3, "tf", row(600.0, 700.0)),
            // beside the tree 3, not under it
            block(4, "tf", ext((200.0, 300.0), (650.0, 750.0))),
            block(5, "", row(800.0, 900.0)),
            block(6, "swaps", row(1000.0, 1200.0)),
            block(7, "", row(1300.0, 1400.0)),
        ];
        for (key, by) in group(&trees, None, GAPS) {
            let t = trees.iter_mut().find(|t| t.key == key).unwrap();
            t.extent.across = (t.extent.across.0 + by, t.extent.across.1 + by);
        }
        let at: Vec<(u64, f32)> = trees.iter().map(|t| (t.key, t.extent.across.0)).collect();
        let want = [
            (1, 0.0),
            (2, 520.0),
            (3, 340.0),
            (4, 340.0),
            (5, 940.0),
            (6, 660.0),
            (7, 1080.0),
        ];
        assert_eq!(at, want);
        let areas = project_areas(trees.clone());
        let names: Vec<&str> = areas.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(names, ["tf", "swaps", ""]);
        assert!(group(&trees, None, GAPS).is_empty(), "a second time");
        assert!(group(&[], None, GAPS).is_empty());
        // together, but not where the grouping would put them: they stay
        let loose = [
            block(1, "a", row(0.0, 100.0)),
            block(2, "a", row(900.0, 1000.0)),
            block(3, "b", row(1010.0, 1100.0)),
        ];
        assert!(group(&loose, None, GAPS).is_empty());
    }

    #[test]
    fn the_trees_of_a_project_go_by_their_root_the_newest_first() {
        let row = |from: f32| ext((0.0, 100.0), (from, from + 100.0));
        let tree = |root: u64, project: &str, from: f32| Block {
            root,
            ..block(root, project, row(from))
        };
        let moved = |trees: &[Block]| -> Vec<(u64, f32)> {
            let shifts = group(trees, None, GAPS);
            let by = |t: &Block| shifts.get(&t.key).copied().unwrap_or(0.0);
            let mut at: Vec<_> = trees
                .iter()
                .map(|t| (t.key, t.extent.across.0 + by(t)))
                .collect();
            at.sort_by(|a, b| a.1.total_cmp(&b.1));
            at
        };
        // the projects stand together, the trees of `b` in the wrong order; `b` stays the first
        let trees = [
            tree(1, "b", 0.0),
            tree(2, "b", 140.0),
            tree(4, "b", 300.0),
            tree(3, "a", 600.0),
        ];
        assert_eq!(
            moved(&trees),
            [(4, 0.0), (2, 140.0), (1, 280.0), (3, 460.0)]
        );
        // in the right order they stay, whatever the gaps; a rounded place is no other place
        let loose = [
            tree(4, "b", 0.0),
            tree(2, "b", 900.0),
            Block {
                extent: ext((200.0, 300.0), (899.9, 950.0)),
                ..tree(1, "b", 0.0)
            },
        ];
        assert!(group(&loose, None, GAPS).is_empty());
    }

    #[test]
    fn only_the_trees_the_grown_one_meets_move_and_past_it() {
        let fixed = block(1, "a", ext((0.0, 500.0), (0.0, 200.0)));
        let others = [
            // below, in the same band: meets, goes under the fixed one
            block(10, "a", ext((0.0, 100.0), (150.0, 250.0))),
            // far right: never meets
            block(20, "a", ext((900.0, 1000.0), (0.0, 100.0))),
            // under the one that moved: pushed again
            block(30, "a", ext((0.0, 100.0), (300.0, 400.0))),
            // above: stays
            block(40, "a", ext((0.0, 100.0), (-300.0, -200.0))),
        ];
        let s = clear(&fixed, &others, GAPS);
        assert_eq!(s.get(&10), Some(&90.0));
        assert!(!s.contains_key(&20) && !s.contains_key(&40));
        // the tree 30 starts at 300 and must clear the moved 10 (240..340 + gap)
        assert_eq!(s[&30], 340.0 + 40.0 - 300.0);
    }
}
