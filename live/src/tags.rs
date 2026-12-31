//! The graph of the tags: the nodes are the tags of the tasks that pass the filters, and an arrow
//! says that work passes from one tag to the other. Pure functions, no egui types: the same tasks
//! give the same picture.
//!
//! An arrow goes from the tag A to the tag B when a task of A blocks a task of B. A tag that both
//! tasks have makes no arrow: only a change of area does. The graph is no true tree, the areas give
//! work to each other in loops; it is drawn as one all the same. In a loop the arrow from the tag
//! with the older task counts, and the others go backward. The column of a tag is the longest chain
//! of the arrows that count before it. Every project has its own trees: a tag of two projects is
//! two nodes, and a link between projects makes no arrow.

use crate::model::Input;
use crate::tree::{self, Block, Extent, Gaps};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// A tag of one project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    /// Its place in the order of the project, the oldest task and the name, from 1. It names the
    /// node in this graph only: with other filters the same tag may have another one.
    pub id: u64,
    /// The project, as `Task::root`.
    pub root: String,
    pub name: String,
    /// The number of its tasks that pass.
    pub count: usize,
    /// The oldest of them.
    pub oldest: u64,
}

impl Node {
    /// What the card and the details say of the number.
    pub fn tasks(&self) -> String {
        match self.count {
            1 => "1 task".into(),
            n => format!("{n} tasks"),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tags {
    /// By id.
    pub nodes: Vec<Node>,
    /// The arrows the columns go by; they make no loop.
    pub forward: Vec<(u64, u64)>,
    /// The other arrows of the loops.
    pub backward: Vec<(u64, u64)>,
}

/// The graph of the tags of the tasks `keep`. A card of a plan is no task and does not count.
pub fn build(input: &Input, keep: &HashSet<u64>) -> Tags {
    let passes = |t: &&crate::model::Task| t.plan.is_none() && keep.contains(&t.id);
    // the tags of each task, each once: a tag may be written twice
    let mut of: HashMap<u64, (&str, BTreeSet<&str>)> = HashMap::new();
    let mut found: BTreeMap<(&str, &str), (usize, u64)> = BTreeMap::new();
    for t in input.nodes.iter().filter(passes) {
        let tags: BTreeSet<&str> = t.tags.iter().map(String::as_str).collect();
        for tag in &tags {
            let (count, oldest) = found.entry((&t.root, tag)).or_insert((0, t.id));
            *count += 1;
            *oldest = t.id.min(*oldest);
        }
        of.insert(t.id, (&t.root, tags));
    }
    let mut found: Vec<_> = found.into_iter().collect();
    found.sort_by_key(|((root, name), (_, oldest))| (*root, *oldest, *name));
    let mut ids: HashMap<(&str, &str), u64> = HashMap::new();
    let mut nodes = Vec::new();
    for (i, ((root, name), (count, oldest))) in found.into_iter().enumerate() {
        let id = i as u64 + 1;
        ids.insert((root, name), id);
        nodes.push(Node {
            id,
            root: root.into(),
            name: name.into(),
            count,
            oldest,
        });
    }
    let mut arrows: BTreeSet<(u64, u64)> = BTreeSet::new();
    for (a, b) in &input.edges {
        let (Some((root, from)), Some((other, to))) = (of.get(a), of.get(b)) else {
            continue;
        };
        if root != other {
            continue;
        }
        for x in from.difference(to) {
            for y in to.difference(from) {
                arrows.insert((ids[&(*root, *x)], ids[&(*root, *y)]));
            }
        }
    }
    let reach = reach(nodes.len(), &arrows);
    // in one project the ids go by the oldest task, then by the name
    let (forward, backward) = arrows
        .into_iter()
        .partition(|(a, b)| a < b || !reach[*b as usize].contains(a));
    Tags {
        nodes,
        forward,
        backward,
    }
}

/// The nodes that can be reached from each of the nodes 1 to `n` along the arrows.
fn reach(n: usize, arrows: &BTreeSet<(u64, u64)>) -> Vec<HashSet<u64>> {
    let mut next: Vec<Vec<u64>> = vec![Vec::new(); n + 1];
    for (a, b) in arrows {
        next[*a as usize].push(*b);
    }
    let from = |start: u64| {
        let (mut seen, mut stack) = (HashSet::new(), vec![start]);
        while let Some(at) = stack.pop() {
            for &to in &next[at as usize] {
                if seen.insert(to) {
                    stack.push(to);
                }
            }
        }
        seen
    };
    (0..=n as u64).map(from).collect()
}

impl Tags {
    pub fn node(&self, id: u64) -> Option<&Node> {
        self.nodes.get((id as usize).checked_sub(1)?)
    }

    pub fn find(&self, root: &str, name: &str) -> Option<&Node> {
        let mut nodes = self.nodes.iter();
        nodes.find(|n| n.root == root && n.name == name)
    }

    /// Every arrow, whatever its direction in the picture.
    pub fn arrows(&self) -> impl Iterator<Item = (u64, u64)> + '_ {
        self.forward.iter().chain(&self.backward).copied()
    }

    /// The tag `id` and the ones an arrow joins it to.
    pub fn near(&self, id: u64) -> HashSet<u64> {
        let ends = self.arrows().filter(|(a, b)| *a == id || *b == id);
        ends.flat_map(|(a, b)| [a, b]).chain([id]).collect()
    }

    /// The trees, the parts the arrows join, in the order of their first tag; the ids ascend.
    fn trees(&self) -> Vec<Vec<u64>> {
        let mut near: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
        for (a, b) in self.arrows() {
            near.entry(a).or_default().push(b);
            near.entry(b).or_default().push(a);
        }
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for n in &self.nodes {
            if !seen.insert(n.id) {
                continue;
            }
            let (mut ids, mut stack) = (Vec::new(), vec![n.id]);
            while let Some(at) = stack.pop() {
                ids.push(at);
                for &to in near.get(&at).into_iter().flatten() {
                    if seen.insert(to) {
                        stack.push(to);
                    }
                }
            }
            ids.sort_unstable();
            out.push(ids);
        }
        out
    }

    /// The centre of every card: `card` is its size and `step` the way from a card to the next one,
    /// both along the columns and across them. The trees stand one under the other. The second value
    /// is the area of each project.
    pub fn places(
        &self,
        card: (f32, f32),
        step: (f32, f32),
        gaps: Gaps,
    ) -> (HashMap<u64, (f32, f32)>, Vec<(String, Extent)>) {
        let mut at = HashMap::new();
        let mut blocks: Vec<Block> = Vec::new();
        for ids in self.trees() {
            let root = self.node(ids[0]).map_or("", |n| &n.root).to_string();
            let top = blocks.last().map_or(0.0, |b| {
                let same = b.project == root;
                b.extent.across.1 + if same { gaps.same } else { gaps.other }
            });
            let layers = tree::layers(&ids, &self.forward, &HashMap::new());
            let (mut right, mut low) = (0.0_f32, top);
            for (id, (column, slot)) in layers {
                let x = column as f32 * step.0;
                let y = top + card.1 / 2.0 + slot * step.1;
                right = right.max(x + card.0 / 2.0);
                low = low.max(y + card.1 / 2.0);
                at.insert(id, (x, y));
            }
            blocks.push(Block {
                key: ids[0],
                project: root,
                root: ids[0],
                extent: Extent {
                    along: (-card.0 / 2.0, right),
                    across: (top, low),
                },
            });
        }
        (at, tree::project_areas(blocks))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::with_plans;

    /// Tasks (id, project, tags) and their links.
    fn input(tasks: &[(u64, &str, &str)], edges: &[(u64, u64)]) -> Input {
        let node = |(id, root, tags): &(u64, &str, &str)| {
            let tags: Vec<&str> = tags.split_whitespace().collect();
            serde_json::json!({"id": id, "title": "t", "state": "todo", "root": root, "tags": tags})
        };
        let nodes: Vec<_> = tasks.iter().map(node).collect();
        serde_json::from_value(serde_json::json!({"nodes": nodes, "edges": edges})).unwrap()
    }

    fn all(input: &Input) -> Tags {
        build(input, &input.nodes.iter().map(|t| t.id).collect())
    }

    /// The names of the ends of `arrows`.
    fn named(tags: &Tags, arrows: &[(u64, u64)]) -> Vec<String> {
        let name = |id| tags.node(id).unwrap().name.clone();
        let mut v: Vec<_> = arrows
            .iter()
            .map(|(a, b)| format!("{}>{}", name(*a), name(*b)))
            .collect();
        v.sort();
        v
    }

    const GAPS: Gaps = Gaps {
        same: 1.0,
        other: 5.0,
    };

    /// The column of a tag of the project `p`.
    fn column(tags: &Tags, name: &str) -> f32 {
        let (at, _) = tags.places((8.0, 8.0), (10.0, 10.0), GAPS);
        at[&tags.find("p", name).unwrap().id].0 / 10.0
    }

    #[test]
    fn the_number_is_of_the_tasks_that_pass_and_a_tag_with_none_is_gone() {
        let i = input(&[(1, "p", "a a b"), (2, "p", "a"), (3, "p", "c")], &[]);
        let t = all(&i);
        let count = |t: &Tags, n: &str| t.find("p", n).map(|n| n.count);
        assert_eq!(count(&t, "a"), Some(2), "a tag written twice counts once");
        assert_eq!(t.find("p", "b").unwrap().tasks(), "1 task");
        assert_eq!(t.find("p", "a").unwrap().tasks(), "2 tasks");
        let t = build(&i, &HashSet::from([2]));
        assert_eq!(count(&t, "a"), Some(1));
        assert_eq!((count(&t, "b"), count(&t, "c")), (None, None));
        assert_eq!(all(&input(&[], &[])), Tags::default());
    }

    #[test]
    fn a_card_of_a_plan_is_not_counted() {
        let json = r#"{"nodes":[{"id":1,"title":"t","state":"todo","root":"p","tags":["a"]}],
            "sessions":[{"id":1,"tasks":[{"id":1,"status":"pending"}],"started":0,"heard":0}],
            "plans":[{"session":1,"proposals":[{"key":"p1","card":9000000000000000,"title":"x",
            "tags":["a","new"],"after":["1"]}]}]}"#;
        let i = with_plans(serde_json::from_str(json).unwrap());
        assert_eq!(i.nodes.len(), 2, "the proposal has a card");
        let t = all(&i);
        assert_eq!(t.nodes.len(), 1);
        assert_eq!(t.nodes[0].count, 1);
    }

    #[test]
    fn a_tag_of_two_projects_is_two_nodes_and_no_arrow_leaves_a_project() {
        let i = input(
            &[(1, "q", "a"), (2, "p", "a"), (3, "p", "b")],
            &[(1, 3), (2, 3)],
        );
        let t = all(&i);
        assert_eq!(t.nodes.len(), 3);
        assert_eq!(t.forward.len(), 1);
        let (a, b) = (t.find("p", "a").unwrap().id, t.find("p", "b").unwrap().id);
        assert_eq!(t.forward, [(a, b)]);
        // one area for each project, by name, with the room of two projects between them
        let (_, areas) = t.places((8.0, 8.0), (10.0, 10.0), GAPS);
        let names: Vec<&str> = areas.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(names, ["p", "q"]);
        assert_eq!(areas[1].1.across.0 - areas[0].1.across.1, GAPS.other);
    }

    #[test]
    fn only_a_change_of_area_is_an_arrow() {
        let tasks = [(1, "p", "live cli"), (2, "p", "live graph")];
        let t = all(&input(&tasks, &[(1, 2)]));
        assert_eq!(named(&t, &t.forward), ["cli>graph"]);
        let tasks = [(1, "p", "live cli"), (2, "p", "live cli")];
        let t = all(&input(&tasks, &[(1, 2)]));
        assert_eq!(t.arrows().count(), 0);
    }

    #[test]
    fn a_true_tree_has_its_levels_whatever_the_ages() {
        // the root has the newest task
        let tasks = [(9, "p", "a"), (2, "p", "b"), (3, "p", "c"), (1, "p", "d")];
        let t = all(&input(&tasks, &[(9, 2), (9, 3), (3, 1)]));
        assert!(t.backward.is_empty());
        let columns = ["a", "b", "c", "d"].map(|n| column(&t, n));
        assert_eq!(columns, [0.0, 1.0, 1.0, 2.0]);
    }

    #[test]
    fn in_a_loop_the_tag_with_the_oldest_task_stands_first() {
        let tasks = [(1, "p", "b"), (2, "p", "a"), (3, "p", "c"), (4, "p", "b")];
        // b > a > c > b
        let t = all(&input(&tasks, &[(1, 2), (2, 3), (3, 4)]));
        assert_eq!(named(&t, &t.forward), ["a>c", "b>a"]);
        assert_eq!(named(&t, &t.backward), ["c>b"]);
        assert_eq!(["b", "a", "c"].map(|n| column(&t, n)), [0.0, 1.0, 2.0]);
        assert_eq!(t.near(t.find("p", "b").unwrap().id).len(), 3);
    }

    #[test]
    fn tags_of_one_age_go_by_name() {
        // the oldest task has both, and they point at each other
        let tasks = [(1, "p", "y x"), (2, "p", "x"), (3, "p", "y")];
        let t = all(&input(&tasks, &[(2, 3), (3, 2)]));
        assert_eq!(named(&t, &t.forward), ["x>y"]);
        assert_eq!(named(&t, &t.backward), ["y>x"]);
    }

    #[test]
    fn no_two_cards_share_a_place_and_the_order_of_the_tasks_does_not_matter() {
        let mut tasks = vec![];
        let tags = ["a b", "b c", "c", "d a", "e", "f", "g c"];
        for i in 0..40u64 {
            tasks.push((
                i + 1,
                if i % 9 == 0 { "q" } else { "p" },
                tags[i as usize % 7],
            ));
        }
        let edges: Vec<_> = (1..40).map(|i| (i, i * 7 % 40 + 1)).collect();
        let t = all(&input(&tasks, &edges));
        let place = |t: &Tags| t.places((8.0, 8.0), (10.0, 10.0), GAPS).0;
        let at = place(&t);
        assert_eq!(at.len(), t.nodes.len());
        for (a, p) in &at {
            for (b, q) in &at {
                assert!(a == b || (p.0 - q.0).abs() >= 8.0 || (p.1 - q.1).abs() >= 8.0);
            }
        }
        tasks.reverse();
        let other = all(&input(&tasks, &edges));
        assert_eq!(other, t);
        assert_eq!(place(&other), at);
    }
}
