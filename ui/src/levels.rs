//! The interaction levels: a stack over the base, which is every task. A focus, a search or a
//! filter opens a level that works only with the tasks of the level below it. The other paths that
//! were taken are kept beside the current one, as branches.
//!
//! A level is a recipe (`By`), not a fixed set: its tasks are counted again from the level below at
//! each update (`Levels::refresh`), so a new task joins the levels it belongs to. This module has no
//! state of the page and draws nothing: the same calls give the same levels.

use crate::model::{self, Chips, Facet, Input, Presets, Span, Values};
use crate::seen::Path;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashSet};

/// The most levels of a branch; the base is not counted.
pub const DEPTH: usize = 10;
/// The most branches: the next one pushes out the one that was not opened for the longest time.
pub const BRANCHES: usize = 3;

/// A filter as a value: what the owner confirmed together.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cut {
    pub texts: Values,
    pub tags: Values,
    pub projects: Values,
    pub chips: Chips,
    pub presets: Presets,
    /// The interval of the time; the one of `presets` while one is on.
    pub span: Span,
}

impl Cut {
    pub fn is_empty(&self) -> bool {
        *self == Cut::default()
    }

    /// The presets count their days from `now`.
    pub fn at(mut self, now: u64) -> Cut {
        if self.presets.any() {
            self.span = self.presets.span(now);
        }
        self
    }

    /// Whether it has a value in `row`: a task has one value there, so a second filter of the same
    /// row on top of this one would find nothing.
    pub fn uses(&self, row: Facet) -> bool {
        match row {
            Facet::Time => self.presets.any() || self.span != Span::default(),
            _ => self.chips.row(row) != Chips::default(),
        }
    }

    /// The tasks of `data` (every task with None) it lets through: the ones of the states whose
    /// chips are on, made in the interval of time, that the search finds when there is one.
    pub fn pass(&self, input: &Input, data: Option<&HashSet<u64>>) -> HashSet<u64> {
        let mut set = model::by_state(input, self.chips);
        set.retain(|id| self.span.holds(*id) && data.is_none_or(|d| d.contains(id)));
        let search = [&self.texts, &self.tags, &self.projects];
        if search.iter().any(|v| !v.is_empty()) {
            let found = model::find(input, &self.texts, &self.tags, &self.projects);
            set.retain(|id| found.contains(id));
        }
        set
    }
}

/// What opened a level.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum By {
    Focus {
        ids: BTreeSet<u64>,
        /// The session whose tasks they are: its id and its Claude Code session.
        session: Option<(u64, String)>,
    },
    Filter(Cut),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Level {
    pub by: By,
    /// Its tasks.
    pub set: HashSet<u64>,
    /// How many tasks it is about (`up`), counted with the set.
    pub about: usize,
}

impl Level {
    fn new(by: By, set: HashSet<u64>) -> Level {
        let mut level = Level { by, set, about: 0 };
        level.about = level.up().len();
        level
    }

    /// Its numbers as its chip has them: the focused tasks of all that are lifted, or what a filter
    /// found, which is all its level has.
    pub fn count(&self) -> String {
        match self.by {
            By::Focus { .. } => format!("{} of {}", self.about, self.set.len()),
            By::Filter(_) => self.set.len().to_string(),
        }
    }

    /// What the numbers of `count` are, in words.
    pub fn count_says(&self) -> String {
        let (n, all) = (self.about, self.set.len());
        match self.by {
            By::Focus { .. } => {
                format!(
                    "{n} focused, {all} in the level with all that they need and that needs them"
                )
            }
            By::Filter(_) => format!("{all} found"),
        }
    }

    /// The tasks the level is about: the focused ones without their cones, or all that a
    /// filter found.
    pub fn up(&self) -> BTreeSet<u64> {
        match &self.by {
            By::Focus { ids, .. } => {
                let held = ids.iter().filter(|id| self.set.contains(id));
                held.copied().collect()
            }
            By::Filter(_) => self.set.iter().copied().collect(),
        }
    }
}

/// The branch has `DEPTH` levels already: nothing was opened.
#[derive(Debug, PartialEq)]
pub struct Full;

/// The tasks of a level made by `by` on the level `below` (the base with None).
fn tasks(by: &By, input: &Input, below: Option<&HashSet<u64>>) -> HashSet<u64> {
    match by {
        By::Filter(cut) => cut.pass(input, below),
        By::Focus { ids, .. } => {
            let mut set = model::cones(input, ids);
            set.retain(|id| below.is_none_or(|b| b.contains(id)));
            set
        }
    }
}

/// What a click on a level does. The hint of the click and the click itself both go by it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Nothing,
    /// To the top level of another branch.
    Switch,
    /// To the level, with nothing above it.
    Open,
    /// To the level; so many above it stay, and the next level starts a branch.
    Split(usize),
    /// To the level; so many above it are deleted.
    Cut(usize),
}

#[derive(Clone, Debug, PartialEq)]
struct Branch {
    levels: Vec<Level>,
    /// How many of its levels are open.
    at: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Levels {
    /// The one opened last is the first.
    branches: Vec<Branch>,
    /// The first branch is the current one; else the page is at the base with no branch.
    current: bool,
    /// Counts the changes.
    pub changes: u64,
}

impl Levels {
    /// The branches as what opened their levels, and whether the first one is open.
    pub fn paths(&self) -> (Vec<Path>, bool) {
        let path = |b: &Branch| Path {
            levels: b.levels.iter().map(|l| l.by.clone()).collect(),
            at: b.at,
        };
        (self.branches.iter().map(path).collect(), self.current)
    }

    /// The levels of `paths` (another page). They have no tasks before `refresh` counts them.
    pub fn of(paths: Vec<Path>, current: bool) -> Levels {
        let level = |by| Level::new(by, HashSet::new());
        let branch = |p: Path| {
            let levels: Vec<Level> = p.levels.into_iter().take(DEPTH).map(level).collect();
            let at = p.at.min(levels.len());
            Branch { levels, at }
        };
        let mut branches: Vec<Branch> = paths.into_iter().map(branch).collect();
        branches.retain(|b| !b.levels.is_empty());
        branches.truncate(BRANCHES);
        Levels {
            current: current && !branches.is_empty(),
            branches,
            changes: 1,
        }
    }

    /// The open levels of the current branch, the lowest first; none at the base.
    pub fn shown(&self) -> &[Level] {
        let first = self.branches.first().filter(|_| self.current);
        first.map_or(&[], |b| &b.levels[..b.at])
    }

    pub fn top(&self) -> Option<&Level> {
        self.shown().last()
    }

    /// The tasks the next level works with; None is every task.
    pub fn data(&self) -> Option<&HashSet<u64>> {
        self.top().map(|l| &l.set)
    }

    /// No level is there, open or not.
    pub fn is_empty(&self) -> bool {
        self.branches.is_empty()
    }

    /// The filters of the open levels, each with the depth of its level, from 1.
    pub fn cuts(&self) -> impl Iterator<Item = (usize, &Cut)> {
        let shown = self.shown().iter().enumerate();
        shown.filter_map(|(i, l)| match &l.by {
            By::Filter(cut) => Some((i + 1, cut)),
            By::Focus { .. } => None,
        })
    }

    /// Opens a level on the open one. Levels that are above it stay as a branch of their own.
    pub fn open(&mut self, by: By, input: &Input) -> Result<(), Full> {
        let below = self.shown().to_vec();
        if below.len() >= DEPTH {
            return Err(Full);
        }
        let set = tasks(&by, input, self.data());
        let level = Level::new(by, set);
        match self.branches.first_mut().filter(|_| self.current) {
            Some(b) if b.at == b.levels.len() => {
                b.levels.push(level);
                b.at += 1;
            }
            _ => {
                let mut levels = below;
                levels.push(level);
                self.start(levels);
            }
        }
        self.changes += 1;
        Ok(())
    }

    /// A new branch is the current one, and the last one may go for it.
    fn start(&mut self, levels: Vec<Level>) {
        let at = levels.len();
        self.branches.insert(0, Branch { levels, at });
        self.branches.truncate(BRANCHES);
        self.current = true;
    }

    /// Focuses the tasks `ids`. They stay the same level when the open one focuses them already.
    /// When none of them is in its data they are focused from the base, in a branch of their own;
    /// it takes the place of a branch that is only a focus, so that a walk from one focus to the
    /// next leaves the other branches alone.
    pub fn focus(
        &mut self,
        ids: BTreeSet<u64>,
        session: Option<(u64, String)>,
        input: &Input,
    ) -> Result<(), Full> {
        let first = self.branches.first_mut().filter(|_| self.current);
        if let Some(b) = first {
            let top = b.at.checked_sub(1).map(|i| &mut b.levels[i].by);
            if let Some(By::Focus {
                ids: old,
                session: s,
            }) = top
            {
                if *old == ids {
                    *s = session;
                    self.changes += 1;
                    return Ok(());
                }
            }
        }
        let inside = |data: &HashSet<u64>| ids.iter().any(|id| data.contains(id));
        let outside = !self.data().is_none_or(inside);
        let by = By::Focus { ids, session };
        if !outside {
            return self.open(by, input);
        }
        let set = tasks(&by, input, None);
        let only_a_focus =
            |b: &Branch| matches!(&b.levels[..], [l] if matches!(l.by, By::Focus { .. }));
        if self.branches.first().is_some_and(only_a_focus) {
            self.branches.remove(0);
        }
        self.start(vec![Level::new(by, set)]);
        self.changes += 1;
        Ok(())
    }

    /// The branches, the one opened last first: their levels, and how many of them are open. Only the
    /// current branch has open ones.
    pub fn rows(&self) -> impl Iterator<Item = (&[Level], Option<usize>)> {
        let rows = self.branches.iter().enumerate();
        rows.map(|(i, b)| (&b.levels[..], (i == 0 && self.current).then_some(b.at)))
    }

    /// The page is at the base and no branch has it open: the list shows the base alone, over the
    /// branches that are kept.
    pub fn alone(&self) -> bool {
        self.rows().all(|(_, at)| at.is_none())
    }

    /// What a click on the level `depth` (0 is the base) of the branch `row` does; with `keep` nothing is
    /// deleted.
    fn step(&self, row: usize, depth: usize, keep: bool) -> Step {
        if row > 0 || !self.current {
            return Step::Switch;
        }
        let b = &self.branches[0];
        match b.levels.len().saturating_sub(depth) {
            0 if b.at == depth => Step::Nothing,
            above if keep && above > 0 && b.at == depth => Step::Nothing,
            0 => Step::Open,
            above if keep => Step::Split(above),
            above => Step::Cut(above),
        }
    }

    /// A click on a level: see `step`.
    pub fn go(&mut self, row: usize, depth: usize, keep: bool) {
        if row >= self.branches.len() {
            return;
        }
        match self.step(row, depth, keep) {
            Step::Nothing => return,
            Step::Switch => {
                let mut b = self.branches.remove(row);
                b.at = b.levels.len();
                // the levels over a split are whole again in the branch that is left
                if let Some(left) = self.branches.first_mut() {
                    left.at = left.levels.len();
                }
                self.branches.insert(0, b);
                self.current = true;
            }
            Step::Open | Step::Split(_) => self.branches[0].at = depth,
            Step::Cut(_) if depth == 0 => {
                self.branches.remove(0);
                self.current = false;
            }
            Step::Cut(_) => {
                let b = &mut self.branches[0];
                b.levels.truncate(depth);
                b.at = depth;
            }
        }
        self.changes += 1;
    }

    /// What `go` would do, in words.
    pub fn says(&self, row: usize, depth: usize, keep: bool) -> String {
        let levels = |n: usize| match n {
            1 => "the level above it".to_string(),
            n => format!("the {n} levels above it"),
        };
        let what = if depth == 0 { "the base" } else { "this level" };
        match self.step(row, depth, keep) {
            Step::Nothing => format!("{what} is open"),
            Step::Switch => "opens the top level of this branch; nothing is deleted".into(),
            Step::Open => format!("opens {what}"),
            Step::Split(n) => format!(
                "opens {what} and keeps {}: the next level starts a new branch",
                levels(n)
            ),
            Step::Cut(n) => {
                let kept = if n == 1 { "it is" } else { "they are" };
                format!(
                    "opens {what} and deletes {}; with ctrl {kept} kept",
                    levels(n)
                )
            }
        }
    }

    /// One level down; the one that was open is deleted. Nothing at the base.
    pub fn down(&mut self) {
        if let Some(depth) = self.shown().len().checked_sub(1) {
            self.go(0, depth, false);
        }
    }

    /// To the base: the levels of the current branch are deleted.
    pub fn base(&mut self) {
        if self.current {
            self.go(0, 0, false);
        }
    }

    /// Takes back the filter of the level `depth`: the level below it is open, and the ones from it on
    /// are deleted, or stay for their branch when levels above the open one are kept.
    pub fn reopen(&mut self, depth: usize) -> Cut {
        let level = self.shown().get(depth.wrapping_sub(1));
        let Some(By::Filter(cut)) = level.map(|l| l.by.clone()) else {
            return Cut::default();
        };
        let split = self.branches[0].at < self.branches[0].levels.len();
        self.go(0, depth - 1, split);
        cut
    }

    /// The focus of a session follows it. `now` gives, for the id and the Claude Code session of one,
    /// what it is now with its tasks; None when it is gone, and then its tasks stay in focus alone.
    pub fn follow(&mut self, now: impl Fn(u64, &str) -> Option<(u64, String, BTreeSet<u64>)>) {
        for l in self.branches.iter_mut().flat_map(|b| &mut b.levels) {
            let By::Focus { ids, session } = &mut l.by else {
                continue;
            };
            let Some((id, claude)) = session.take() else {
                continue;
            };
            if let Some((id, claude, tasks)) = now(id, &claude) {
                (*session, *ids) = (Some((id, claude)), tasks);
            }
        }
    }

    /// Counts the tasks of every level again. A focus whose tasks are all gone closes, with the levels
    /// above it.
    pub fn refresh(&mut self, input: &Input, now: u64) {
        self.changes += 1;
        let there: HashSet<u64> = input.nodes.iter().map(|t| t.id).collect();
        for b in &mut self.branches {
            let mut below: Option<HashSet<u64>> = None;
            let mut stays = b.levels.len();
            for (i, l) in b.levels.iter_mut().enumerate() {
                match &mut l.by {
                    By::Focus { ids, .. } => ids.retain(|id| there.contains(id)),
                    By::Filter(cut) => *cut = std::mem::take(cut).at(now),
                }
                l.set = tasks(&l.by, input, below.as_ref());
                l.about = l.up().len();
                if matches!(l.by, By::Focus { .. }) && l.about == 0 {
                    stays = i;
                    break;
                }
                below = Some(l.set.clone());
            }
            b.levels.truncate(stays);
            b.at = b.at.min(stays);
        }
        self.current &= self.branches.first().is_some_and(|b| !b.levels.is_empty());
        self.branches.retain(|b| !b.levels.is_empty());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 1 to 3 and 4 to 6 in a chain each, 7 and 8 alone; the even ones are bugs, 1 to 4 are open.
    fn input() -> Input {
        let node = |i: u64| {
            let state = if i < 5 { "todo" } else { "done" };
            let kind = if i.is_multiple_of(2) { "bug" } else { "task" };
            format!(r#"{{"id":{i},"title":"t{i}","state":"{state}","type":"{kind}"}}"#)
        };
        let nodes: Vec<String> = (1..=8).map(node).collect();
        let nodes = nodes.join(",");
        let json = format!(r#"{{"nodes":[{nodes}],"edges":[[1,2],[2,3],[4,5],[5,6]]}}"#);
        serde_json::from_str(&json).unwrap()
    }

    fn levels() -> Levels {
        Levels::default()
    }

    fn text(q: &str) -> By {
        By::Filter(Cut {
            texts: Values::texts([q].into_iter(), false),
            ..Default::default()
        })
    }

    fn bugs() -> Cut {
        let chips = Chips {
            bug: true,
            ..Default::default()
        };
        Cut {
            chips,
            ..Default::default()
        }
    }

    fn focus(l: &mut Levels, ids: &[u64]) {
        let ids = ids.iter().copied().collect();
        l.focus(ids, None, &input()).unwrap();
    }

    fn data(l: &Levels) -> Option<BTreeSet<u64>> {
        l.data().map(|d| d.iter().copied().collect())
    }

    fn set(ids: &[u64]) -> Option<BTreeSet<u64>> {
        Some(ids.iter().copied().collect())
    }

    #[test]
    fn a_level_works_only_with_the_tasks_of_the_one_below() {
        let mut l = levels();
        assert_eq!(data(&l), None, "the base is every task");
        focus(&mut l, &[2]);
        assert_eq!(data(&l), set(&[1, 2, 3]));
        l.open(text("t8"), &input()).unwrap();
        assert_eq!(data(&l), set(&[]), "8 is not in the focus");
        l.down();
        l.open(By::Filter(bugs()), &input()).unwrap();
        assert_eq!(data(&l), set(&[2]));
        l.down();
        assert_eq!(data(&l), set(&[1, 2, 3]));
        l.down();
        l.down();
        assert_eq!(data(&l), None);
        assert!(l.is_empty());
        // a focus on a filter has only the tasks that passed it
        l.open(By::Filter(bugs()), &input()).unwrap();
        focus(&mut l, &[2]);
        assert_eq!(data(&l), set(&[2]));
        l.base();
        assert!(l.is_empty() && l.top().is_none());
    }

    #[test]
    fn the_levels_are_the_same_in_another_page() {
        let mut l = levels();
        focus(&mut l, &[2]);
        l.open(By::Filter(bugs()), &input()).unwrap();
        // a branch beside it, and the filter above the open level is kept
        l.go(0, 1, true);
        l.open(text("t1"), &input()).unwrap();
        l.go(1, 0, true);
        l.go(0, 1, true);
        let (paths, current) = l.paths();
        assert_eq!(paths.len(), 2);
        let json = serde_json::to_string(&paths).unwrap();
        let mut other = Levels::of(serde_json::from_str(&json).unwrap(), current);
        other.refresh(&input(), 0);
        assert_eq!(other.branches, l.branches);
        assert_eq!(data(&other), data(&l));
        // nothing is there to show
        assert!(Levels::of(Vec::new(), true).top().is_none());
    }

    #[test]
    fn the_values_of_one_level_widen_it() {
        let mut l = levels();
        let mut cut = bugs();
        cut.chips.task = true;
        cut.texts = Values::texts(["t1", "t2"].into_iter(), false);
        l.open(By::Filter(cut), &input()).unwrap();
        assert_eq!(data(&l), set(&[1, 2]));
    }

    #[test]
    fn the_eleventh_level_does_not_open() {
        let mut l = levels();
        for _ in 0..DEPTH {
            assert_eq!(l.open(text("t"), &input()), Ok(()));
        }
        let was = l.clone();
        assert_eq!(l.open(text("t"), &input()), Err(Full));
        assert_eq!(l, was);
    }

    #[test]
    fn a_filter_that_is_taken_back_closes_its_level_and_the_ones_above() {
        let mut l = levels();
        focus(&mut l, &[2]);
        l.open(By::Filter(bugs()), &input()).unwrap();
        l.open(text("t2"), &input()).unwrap();
        let used = l.cuts().find(|(_, c)| c.uses(Facet::Kind));
        assert_eq!(used.map(|(depth, _)| depth), Some(2));
        assert!(!l.cuts().any(|(_, c)| c.uses(Facet::Status)));
        assert_eq!(l.reopen(2), bugs());
        assert_eq!((l.shown().len(), data(&l)), (1, set(&[1, 2, 3])));
        // a focus has no filter to take back
        assert!(l.reopen(1).is_empty() && l.shown().len() == 1);
    }

    #[test]
    fn a_focus_outside_the_data_starts_from_the_base_and_replaces_a_lone_focus() {
        let mut l = levels();
        focus(&mut l, &[2]);
        focus(&mut l, &[2]);
        assert_eq!(l.shown().len(), 1, "the same focus is no new level");
        let mut wide = input();
        wide.edges.push((1, 4));
        l.focus(BTreeSet::from([1]), None, &wide).unwrap();
        assert_eq!(l.shown().len(), 2);
        assert_eq!(
            data(&l),
            set(&[1, 2, 3]),
            "inside: 4 is not in the level below"
        );
        focus(&mut l, &[7]);
        assert_eq!((l.branches.len(), data(&l)), (2, set(&[7])));
        focus(&mut l, &[8]);
        assert_eq!((l.branches.len(), data(&l)), (2, set(&[8])));
        // the branch that was left is there
        l.base();
        assert_eq!((l.branches.len(), data(&l)), (1, None));
    }

    /// The levels of each branch and how many are open.
    fn rows(l: &Levels) -> Vec<(usize, Option<usize>)> {
        l.rows().map(|(all, at)| (all.len(), at)).collect()
    }

    fn stack(n: usize) -> Levels {
        let mut l = levels();
        for _ in 0..n {
            l.open(text("t"), &input()).unwrap();
        }
        l
    }

    #[test]
    fn a_split_makes_a_branch_only_with_its_first_new_level() {
        let mut l = stack(3);
        l.go(0, 1, true);
        assert_eq!(rows(&l), [(3, Some(1))]);
        // back to the top: nothing was split
        l.go(0, 3, true);
        assert_eq!(rows(&l), [(3, Some(3))]);
        l.go(0, 1, true);
        l.open(By::Filter(bugs()), &input()).unwrap();
        assert_eq!(rows(&l), [(2, Some(2)), (3, None)]);
        // from the base too
        l.go(0, 0, true);
        assert_eq!((rows(&l), data(&l)), (vec![(2, Some(0)), (3, None)], None));
        l.open(text("t1"), &input()).unwrap();
        assert_eq!(rows(&l), [(1, Some(1)), (2, None), (3, None)]);
        // a split at its tenth level is no limit for the levels under it
        let mut l = stack(DEPTH);
        l.go(0, 2, true);
        assert_eq!(l.open(text("t"), &input()), Ok(()));
        assert_eq!(rows(&l), [(3, Some(3)), (DEPTH, None)]);
    }

    #[test]
    fn a_plain_click_deletes_what_is_above_and_the_base_the_whole_row() {
        let mut l = stack(3);
        l.go(0, 1, false);
        assert_eq!(rows(&l), [(1, Some(1))]);
        let mut l = stack(3);
        l.go(0, 2, true);
        l.go(0, 2, false);
        assert_eq!(rows(&l), [(2, Some(2))], "also after a split");
        l.go(0, 1, true);
        l.open(text("t"), &input()).unwrap();
        l.go(0, 0, false);
        assert_eq!((rows(&l), data(&l)), (vec![(2, None)], None));
        // the next level starts a row, and the other one stays
        l.open(text("t"), &input()).unwrap();
        assert_eq!(rows(&l), [(1, Some(1)), (2, None)]);
    }

    #[test]
    fn a_click_on_another_row_opens_its_top_and_the_fourth_pushes_out_the_oldest() {
        for keep in [false, true] {
            // rows of 1, 2 and 3 levels, the last one opened first
            let mut l = stack(3);
            l.go(0, 1, true);
            l.open(text("t"), &input()).unwrap();
            l.go(0, 0, true);
            l.open(text("t"), &input()).unwrap();
            assert_eq!(rows(&l), [(1, Some(1)), (2, None), (3, None)]);
            l.go(2, 1, keep);
            assert_eq!(rows(&l), [(3, Some(3)), (1, None), (2, None)]);
            // the one of 2 levels was not opened for the longest time
            l.go(0, 0, true);
            l.open(text("t"), &input()).unwrap();
            assert_eq!(rows(&l), [(1, Some(1)), (3, None), (1, None)]);
            // at the base every row is another one, the first too
            l.base();
            l.go(0, 0, keep);
            assert_eq!(rows(&l), [(3, Some(3)), (1, None)]);
        }
    }

    #[test]
    fn the_hint_says_what_the_click_does() {
        for split in [None, Some(0), Some(2)] {
            let mut l = stack(3);
            l.go(0, 2, true);
            l.open(text("t"), &input()).unwrap();
            l.open(text("t"), &input()).unwrap();
            if let Some(at) = split {
                l.go(0, at, true);
            }
            let was = rows(&l);
            for (row, depth) in (0..2).flat_map(|r| (0..=was[r].0).map(move |d| (r, d))) {
                for keep in [false, true] {
                    let (says, mut next) = (l.says(row, depth, keep), l.clone());
                    next.go(row, depth, keep);
                    let count = |l: &Levels| rows(l).iter().map(|r| r.0).sum::<usize>();
                    let gone = count(&l) - count(&next);
                    let case = format!("{split:?} {row} {depth} {keep}: {says}");
                    assert_eq!(says.contains("deletes"), gone > 0, "{case}");
                    if gone > 1 {
                        assert!(says.contains(&format!("the {gone} levels")), "{case}");
                    }
                    assert_eq!(says.contains("is open"), next == l, "{case}");
                    assert_eq!(says.contains("branch;"), row > 0, "{case}");
                    let splits = rows(&next)[..]
                        .first()
                        .is_some_and(|r| r.1.unwrap_or(r.0) < r.0);
                    assert!(!says.contains("starts a new branch") || splits, "{case}");
                }
            }
        }
    }

    #[test]
    fn an_update_counts_every_level_again() {
        let mut l = levels();
        focus(&mut l, &[2]);
        l.open(By::Filter(bugs()), &input()).unwrap();
        let mut next = input();
        next.edges.push((8, 2));
        l.refresh(&next, 0);
        assert_eq!(data(&l), set(&[2, 8]), "it joins both levels");
        next.edges.push((4, 1));
        l.refresh(&next, 0);
        assert_eq!(data(&l), set(&[2, 4, 8]), "a blocker of a blocker too");
        let counts: Vec<String> = l.shown().iter().map(Level::count).collect();
        assert_eq!(counts, ["1 of 5", "3"]);
        next.nodes.retain(|t| t.id != 2);
        l.refresh(&next, 0);
        assert_eq!(data(&l), None);
        assert!(l.is_empty(), "the focus and what is above it close");
    }

    #[test]
    fn the_days_of_a_preset_go_on_with_an_update() {
        const DAY: u64 = 86400;
        let cut = Cut {
            presets: Presets::opening(),
            ..Default::default()
        };
        let mut l = levels();
        l.open(By::Filter(cut.at(9 * DAY)), &input()).unwrap();
        l.refresh(&input(), 20 * DAY);
        let span = l.cuts().next().unwrap().1.span;
        assert_eq!(span, Presets::opening().span(20 * DAY));
    }

    #[test]
    fn the_focus_of_a_session_follows_its_tasks_in_place() {
        let mut l = levels();
        let session = Some((9, "c".to_string()));
        l.focus(BTreeSet::from([2]), session, &input()).unwrap();
        l.follow(|id, claude| {
            assert_eq!((id, claude), (9, "c"));
            Some((10, "c".into(), BTreeSet::from([2, 7])))
        });
        l.refresh(&input(), 0);
        assert_eq!((l.shown().len(), data(&l)), (1, set(&[1, 2, 3, 7])));
        l.follow(|_, _| None);
        let By::Focus { ids, session } = &l.top().unwrap().by else {
            panic!("a focus")
        };
        assert_eq!((ids.len(), session), (2, &None));
    }
}
