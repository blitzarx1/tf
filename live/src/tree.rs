//! The redraw of one tree of the tree view: the layered layout of the tasks of a single tree, and
//! the shift of the other trees that its new size pushes into. Pure functions on two axes, `along`
//! (the levels: a blocker stands before the task it blocks) and `across` (inside a level); the app
//! maps them to x and y. The same input gives the same places.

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
    let edges: Vec<(u64, u64)> = edges
        .iter()
        .filter(|(a, b)| a != b && ids.contains(a) && ids.contains(b))
        .copied()
        .collect();
    let mut level: BTreeMap<u64, usize> = ids.iter().map(|id| (*id, 0)).collect();
    // a cycle cannot be worked, but it must not hang the page: the passes are bounded
    for _ in 0..ids.len() {
        let mut moved = false;
        for (a, b) in &edges {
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

/// A tree in the picture: its key, the project it is of and where it is.
#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub key: u64,
    pub project: String,
    pub extent: Extent,
}

/// The gaps across between two trees: of one project, and of two.
#[derive(Debug, Clone, Copy)]
pub struct Gaps {
    pub same: f32,
    pub other: f32,
}

/// How far the other trees move across to make room for the tree `fixed`, by the key of each tree.
/// A tree that does not meet anything stays; the others, in the order of their place across, go
/// past what they meet. Nothing else moves: two trees that stay may be closer than the gap of two
/// projects, as the owner left them.
pub fn clear(fixed: &Block, others: &[Block], gaps: Gaps) -> BTreeMap<u64, f32> {
    let mut order: Vec<&Block> = others.iter().collect();
    order.sort_by(|a, b| {
        (a.extent.across.0, a.key)
            .partial_cmp(&(b.extent.across.0, b.key))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    // what is placed, and whether it moved: the fixed tree counts as moved, it is what changed
    let mut placed = vec![(fixed.extent, fixed.project.as_str(), true)];
    let mut shifts = BTreeMap::new();
    for Block {
        key,
        project,
        extent,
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

/// The areas of the projects: the trees in the order of their place across, and one area for every
/// run of trees of the same project. After a layout by project that is one area for each; where
/// the owner put a tree of another project between two trees, the area has a part on each side.
pub fn project_areas(mut trees: Vec<Block>) -> Vec<(String, Extent)> {
    trees.sort_by(|a, b| {
        (a.extent.across.0, a.key)
            .partial_cmp(&(b.extent.across.0, b.key))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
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
