//! The layer a focus lifts above the graph: the focused tasks and their generations in a tree of
//! their own, so that they stand close to each other however far apart they are in the graph, the
//! ground. Pure functions: which tasks go up and where their cards stand. The same input gives the
//! same places. The page draws the ground, a shade over it and the layer (`App::raise`).

use crate::model::{self, Input};
use crate::tree;
use eframe::egui::{Pos2, Vec2};
use std::collections::{BTreeSet, HashMap, HashSet};

/// The tasks that go up: the focused ones and those at most `n` links from one of them.
pub fn members(input: &Input, focus: &BTreeSet<u64>, n: usize) -> HashSet<u64> {
    let near = focus.iter().flat_map(|id| model::near(input, *id, n));
    near.collect()
}

/// The places of the cards of `layer` (the lifted tasks and the links between them): each tree in
/// levels from left to right, a blocker as close to the first task it blocks as the links let it,
/// and the trees one under the other. `step` is from a level to the next and from a card to the one
/// under it. The cards and the trees go down in the order they have on the `ground`.
pub fn places(layer: &Input, ground: &HashMap<u64, Pos2>, step: Vec2) -> HashMap<u64, Pos2> {
    let prior: HashMap<u64, f32> = ground.iter().map(|(id, p)| (*id, p.y)).collect();
    let order = model::order(layer);
    let mut trees = model::forest(layer, |_| true);
    let top = |t: &model::Tree| {
        let across = t.ids.iter().filter_map(|id| prior.get(id));
        across.copied().fold(f32::MAX, f32::min)
    };
    trees.sort_by(|a, b| top(a).total_cmp(&top(b)).then(a.ids[0].cmp(&b.ids[0])));
    let (mut out, mut from) = (HashMap::new(), 0.0);
    for t in &trees {
        let slots = tree::close_layers(&t.ids, &order, &prior);
        let mut last = 0.0_f32;
        for (id, (level, slot)) in slots {
            let at = Vec2::new(level as f32, from + slot) * step;
            out.insert(id, at.to_pos2());
            last = last.max(slot);
        }
        // half a card more than between two cards of a tree
        from += last + 1.5;
    }
    out
}

/// Moves all of `places` together, so that the cards of `fixed` stand where it says, or their
/// middle does when they are several.
pub fn anchor(places: &mut HashMap<u64, Pos2>, fixed: &HashMap<u64, Pos2>) {
    let mut ids: Vec<&u64> = fixed.keys().filter(|id| places.contains_key(id)).collect();
    if ids.is_empty() {
        return;
    }
    // a sum of floats goes by its order
    ids.sort_unstable();
    let by = ids
        .iter()
        .fold(Vec2::ZERO, |sum, id| sum + (fixed[id] - places[id]))
        / ids.len() as f32;
    for p in places.values_mut() {
        *p += by;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::pos2;

    const STEP: Vec2 = Vec2::new(100.0, 10.0);

    fn input(ids: &[u64], edges: &[(u64, u64)]) -> Input {
        let node = |id: &u64| format!(r#"{{"id":{id},"title":"t","state":"todo"}}"#);
        let nodes: Vec<String> = ids.iter().map(node).collect();
        let edges: Vec<String> = edges.iter().map(|(a, b)| format!("[{a},{b}]")).collect();
        let json = format!(
            r#"{{"nodes":[{}],"edges":[{}]}}"#,
            nodes.join(","),
            edges.join(",")
        );
        serde_json::from_str(&json).unwrap()
    }

    /// The layer of `focus` with `n` generations; on the ground each task is in a column of its id.
    fn lifted(all: &Input, focus: &[u64], n: usize) -> HashMap<u64, Pos2> {
        let ground: HashMap<u64, Pos2> = all
            .nodes
            .iter()
            .map(|t| (t.id, pos2(t.id as f32 * STEP.x, 0.0)))
            .collect();
        let focus = BTreeSet::from_iter(focus.iter().copied());
        let layer = model::only(all, &members(all, &focus, n));
        let mut at = places(&layer, &ground, STEP);
        let fixed = focus.iter().map(|id| (*id, ground[id])).collect();
        anchor(&mut at, &fixed);
        at
    }

    /// 1 to 8 in a chain, and 1 blocks 8 too: one link and seven columns away.
    fn chain() -> Input {
        let mut edges: Vec<(u64, u64)> = (1..8).map(|i| (i, i + 1)).collect();
        edges.push((1, 8));
        input(&[1, 2, 3, 4, 5, 6, 7, 8], &edges)
    }

    #[test]
    fn a_blocker_many_columns_away_stands_one_column_from_the_focused_task() {
        let at = lifted(&chain(), &[8], 2);
        let mut ids: Vec<u64> = at.keys().copied().collect();
        ids.sort_unstable();
        assert_eq!(ids, [1, 6, 7, 8]);
        // the focused card does not move
        assert_eq!(at[&8], pos2(800.0, 0.0));
        assert_eq!((at[&7].x, at[&1].x, at[&6].x), (700.0, 700.0, 600.0));
        assert!(at[&7].y != at[&1].y);
        assert_eq!(at, lifted(&chain(), &[8], 2), "the same every time");
    }

    #[test]
    fn a_blocker_stands_left_of_all_it_blocks_and_no_two_cards_meet() {
        // 1 blocks 2 and 4, 2 blocks 3, 3 blocks 4, 5 blocks 4 only
        let all = input(&[1, 2, 3, 4, 5], &[(1, 2), (2, 3), (3, 4), (1, 4), (5, 4)]);
        let at = lifted(&all, &[4], 3);
        for (a, b) in &all.edges {
            assert!(at[a].x < at[b].x, "{a} {b}");
        }
        assert_eq!(at[&5].x, at[&4].x - STEP.x);
        for (a, p) in &at {
            for (b, q) in &at {
                let clear = (p.x - q.x).abs() >= STEP.x || (p.y - q.y).abs() >= STEP.y;
                assert!(a == b || clear, "{a} {b}");
            }
        }
    }

    #[test]
    fn trees_go_one_under_the_other_and_their_middle_stays() {
        let all = input(&[1, 2, 3, 4], &[(1, 2), (3, 4)]);
        let at = lifted(&all, &[2, 4], 1);
        assert_eq!(at.len(), 4);
        // the columns start together
        assert_eq!((at[&1].x, at[&2].x), (at[&3].x, at[&4].x));
        assert_eq!((at[&4].y - at[&2].y).abs(), 1.5 * STEP.y);
        assert_eq!(at[&2].lerp(at[&4], 0.5), pos2(300.0, 0.0));
    }

    #[test]
    fn a_task_that_is_not_there_lifts_nothing() {
        assert!(members(&chain(), &BTreeSet::from([99]), 3).is_empty());
    }
}
