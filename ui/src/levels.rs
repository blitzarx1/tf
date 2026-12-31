//! The interaction levels: a stack over the base. A focus, a search or a filter opens a level that works
//! only with the tasks of the level below it. The base is every task, or a custom base layer: levels that
//! the owner saved as one (`Saved`), which stay until they are deleted.
//!
//! A level is a recipe (`By`), not a fixed set: its tasks are counted again from the level below at
//! each update (`Levels::refresh`), so a new task joins the levels it belongs to. A saved layer is a list of
//! such recipes, worked through from every task. This module has no
//! state of the page and draws nothing: the same calls give the same levels.

use crate::model::{self, Chips, Facet, Input, Presets, Side, Span, Values};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashSet};

/// The most levels over the base, which is not counted.
pub const DEPTH: usize = 10;
/// The most saved layers: the next one pushes out the one that was opened the longest time ago.
pub const SAVED: usize = 5;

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

/// A level as a recipe: what opened it, and the tasks that the owner unfolded in it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Recipe {
    pub by: By,
    #[serde(default)]
    pub unfolded: BTreeSet<u64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Level {
    pub by: By,
    /// The tasks of the cones that the owner unfolded: every level opens with folded ones.
    unfolded: BTreeSet<u64>,
    /// Its tasks: the ones it is about and the unfolded ones. The next level works with them.
    pub set: HashSet<u64>,
    /// The unfolded tasks that a filter of the open levels leaves out.
    pub faded: HashSet<u64>,
    /// The tasks it is about: the focused ones, or what the filter found. They are never folded.
    about: BTreeSet<u64>,
}

impl Level {
    pub fn new(by: By) -> Level {
        Level::of(Recipe {
            by,
            unfolded: BTreeSet::new(),
        })
    }

    fn of(recipe: Recipe) -> Level {
        Level {
            by: recipe.by,
            unfolded: recipe.unfolded,
            set: HashSet::new(),
            faded: HashSet::new(),
            about: BTreeSet::new(),
        }
    }

    fn recipe(&self) -> Recipe {
        Recipe {
            by: self.by.clone(),
            unfolded: self.unfolded.clone(),
        }
    }

    /// Counts its tasks again. `below` are the levels it stands on, which are counted; the ones of an open
    /// saved layer too.
    fn count_on(&mut self, below: &[&Level], input: &Input) {
        self.about = tasks(&self.by, input, below.last().map(|l| &l.set));
        let nodes = input.nodes.iter().map(|t| t.id);
        let open: HashSet<u64> = nodes.filter(|id| self.unfolded.contains(id)).collect();
        self.set = open.iter().chain(&self.about).copied().collect();
        let all = below.iter().copied().chain([&*self]);
        let pass = all.fold(open.clone(), |left, l| match &l.by {
            By::Filter(cut) if !left.is_empty() => cut.pass(input, Some(&left)),
            _ => left,
        });
        let left_out = |id: &u64| !pass.contains(id) && !self.about.contains(id);
        self.faded = open.into_iter().filter(left_out).collect();
    }

    /// It focuses tasks that are all gone.
    fn lost(&self) -> bool {
        matches!(self.by, By::Focus { .. }) && self.about.is_empty()
    }

    /// Its number as its chip has it: the tasks it is about, of all that it shows when cones are unfolded.
    pub fn count(&self) -> String {
        match (self.about.len(), self.set.len()) {
            (n, all) if n == all => n.to_string(),
            (n, all) => format!("{n} of {all}"),
        }
    }

    /// What the numbers of `count` are, in words.
    pub fn count_says(&self) -> String {
        let (n, all) = (self.about.len(), self.set.len());
        let what = match self.by {
            By::Focus { .. } => "focused",
            By::Filter(_) => "found",
        };
        match n == all {
            true => format!("{n} {what}"),
            false => format!("{n} {what}, {all} shown with the unfolded cones"),
        }
    }

    /// The tasks the level is about: the focused ones, or all that a filter found; no unfolded one.
    pub fn up(&self) -> &BTreeSet<u64> {
        &self.about
    }
}

/// How much of a cone of a task is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cone {
    /// So many tasks of it are hidden.
    Folded(usize),
    /// All of it is shown, and so many of its tasks can be folded.
    Open(usize),
    /// All of it is what the level is about, which is never folded.
    Held,
    /// The task has none on this side.
    Empty,
}

/// There are `DEPTH` levels already: nothing was opened.
#[derive(Debug, PartialEq)]
pub struct Full;

/// The tasks a level made by `by` on the level `below` (the base with None) is about.
fn tasks(by: &By, input: &Input, below: Option<&HashSet<u64>>) -> BTreeSet<u64> {
    match by {
        By::Filter(cut) => cut.pass(input, below).into_iter().collect(),
        By::Focus { ids, .. } => {
            let there = input.nodes.iter().map(|t| t.id);
            let there = there.filter(|id| ids.contains(id));
            there
                .filter(|id| below.is_none_or(|b| b.contains(id)))
                .collect()
        }
    }
}

/// Counts the tasks of all `levels`, the lowest first, on the levels `base` of an open saved layer. A focus
/// whose tasks are all gone closes, with the levels above it.
fn count(base: &[Level], levels: &mut Vec<Level>, input: &Input) {
    for i in 0..levels.len() {
        let (below, rest) = levels.split_at_mut(i);
        let below: Vec<&Level> = base.iter().chain(&*below).collect();
        rest[0].count_on(&below, input);
        if rest[0].lost() {
            levels.truncate(i);
            return;
        }
    }
}

/// A custom base layer as it is kept: its name, none when it has the chips of its filters, and what it is
/// made of, the lowest first.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Body {
    #[serde(default)]
    pub name: Option<String>,
    pub steps: Vec<Recipe>,
}

/// The same with its number, and when it was opened last: a greater one is later.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Record {
    pub id: u64,
    pub opened: u64,
    pub body: Body,
}

/// A custom base layer: levels that the owner saved as one. It has at least one step.
#[derive(Clone, Debug, PartialEq)]
pub struct Saved {
    pub id: u64,
    pub name: Option<String>,
    steps: Vec<Level>,
    opened: u64,
}

impl Saved {
    fn of(r: Record) -> Option<Saved> {
        (!r.body.steps.is_empty()).then(|| Saved {
            id: r.id,
            name: r.body.name,
            steps: r.body.steps.into_iter().map(Level::of).collect(),
            opened: r.opened,
        })
    }

    pub fn record(&self) -> Record {
        Record {
            id: self.id,
            opened: self.opened,
            body: Body {
                name: self.name.clone(),
                steps: self.steps.iter().map(Level::recipe).collect(),
            },
        }
    }

    pub fn steps(&self) -> &[Level] {
        &self.steps
    }

    /// The layer as one level: its last step, which has the tasks that passed them all.
    pub fn level(&self) -> &Level {
        &self.steps[self.steps.len() - 1]
    }

    fn count(&mut self, input: &Input) {
        for i in 0..self.steps.len() {
            let (below, rest) = self.steps.split_at_mut(i);
            rest[0].count_on(&below.iter().collect::<Vec<_>>(), input);
        }
    }
}

/// What a click on a chip of the list does. The hint of the click and the click itself both go by it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Nothing,
    /// The layer is open; so many levels are deleted.
    Open(usize),
}

/// A focus of cards of a plan alone: they have no id that lasts, so it is not saved.
#[derive(Debug, PartialEq)]
pub struct Passing;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Levels {
    /// The custom base layers, in the order they were made.
    saved: Vec<Saved>,
    /// The saved layer that is the base; None is every task.
    base: Option<u64>,
    /// The levels over the base, the lowest first. The last one is open.
    stack: Vec<Level>,
    /// The tasks folded away at the base of every task. A level from there finds them all the same.
    hidden: BTreeSet<u64>,
    /// The saved layers that changed since `take_changed`, a deleted one too.
    changed: BTreeSet<u64>,
    /// Counts the changes.
    pub changes: u64,
}

impl Levels {
    /// The levels over the base as what opened them.
    pub fn recipes(&self) -> Vec<Recipe> {
        self.stack.iter().map(Level::recipe).collect()
    }

    /// Opens what another page showed: the saved layer `base`, which this page may not have yet, with
    /// `levels` over it. They have no tasks before `refresh` counts them.
    pub fn show(&mut self, base: Option<Record>, levels: Vec<Recipe>) {
        self.base = base.and_then(Saved::of).map(|b| {
            let id = b.id;
            if self.find(id).is_none() {
                self.saved.push(b);
            }
            id
        });
        self.stack = levels.into_iter().take(DEPTH).map(Level::of).collect();
        self.changes += 1;
    }

    /// Takes the saved layers from the store. They have no tasks before `refresh` counts them.
    pub fn load(&mut self, saved: Vec<Record>) {
        self.saved = saved.into_iter().filter_map(Saved::of).collect();
        self.saved.sort_by_key(|s| s.id);
        self.changes += 1;
    }

    /// The saved layers that changed since the last call, for the store; None for a deleted one.
    pub fn take_changed(&mut self) -> Vec<(u64, Option<Record>)> {
        let ids = std::mem::take(&mut self.changed);
        let now = |id| (id, self.find(id).map(Saved::record));
        ids.into_iter().map(now).collect()
    }

    pub fn saved(&self) -> &[Saved] {
        &self.saved
    }

    pub fn find(&self, id: u64) -> Option<&Saved> {
        self.saved.iter().find(|s| s.id == id)
    }

    /// The saved layer that is the base.
    pub fn custom(&self) -> Option<&Saved> {
        self.base.and_then(|id| self.find(id))
    }

    /// The levels over the base, the lowest first.
    pub fn stack(&self) -> &[Level] {
        &self.stack
    }

    /// The open levels, the lowest first, each of them a layer over the graph; an open saved layer is the
    /// first one. None at the base of every task.
    pub fn shown(&self) -> Vec<&Level> {
        let base = self.custom().map(Saved::level);
        base.into_iter().chain(&self.stack).collect()
    }

    pub fn top(&self) -> Option<&Level> {
        let base = || self.custom().map(Saved::level);
        self.stack.last().or_else(base)
    }

    /// The tasks the next level works with; None is every task.
    pub fn data(&self) -> Option<&HashSet<u64>> {
        self.top().map(|l| &l.set)
    }

    /// The filters of the levels over the base, each with the depth of its level, from 1. A saved layer is one
    /// thing: its filters are not among them.
    pub fn cuts(&self) -> impl Iterator<Item = (usize, &Cut)> {
        let stack = self.stack.iter().enumerate();
        stack.filter_map(|(i, l)| match &l.by {
            By::Filter(cut) => Some((i + 1, cut)),
            By::Focus { .. } => None,
        })
    }

    /// Opens a level on the open one.
    pub fn open(&mut self, by: By, input: &Input) -> Result<(), Full> {
        if self.stack.len() >= DEPTH {
            return Err(Full);
        }
        let mut level = Level::new(by);
        let base = self.custom().map_or(&[][..], Saved::steps);
        let below: Vec<&Level> = base.iter().chain(&self.stack).collect();
        level.count_on(&below, input);
        self.stack.push(level);
        self.changes += 1;
        Ok(())
    }

    /// Focuses the tasks `ids`. They stay the same level when the open one focuses them already.
    /// When none of them is in its data they are focused from every task, and the open levels go.
    pub fn focus(
        &mut self,
        ids: BTreeSet<u64>,
        session: Option<(u64, String)>,
        input: &Input,
    ) -> Result<(), Full> {
        if let Some(By::Focus {
            ids: old,
            session: s,
        }) = self.stack.last_mut().map(|l| &mut l.by)
        {
            if *old == ids {
                *s = session;
                self.changes += 1;
                return Ok(());
            }
        }
        let inside = |data: &HashSet<u64>| ids.iter().any(|id| data.contains(id));
        if !self.data().is_none_or(inside) {
            self.base();
        }
        self.open(By::Focus { ids, session }, input)
    }

    /// What a click on the chip `depth` of a row does. The row is the one of the saved layer `row`, or the one
    /// of every task with None; its chip 0 is the base, and only the row of the base in use has more.
    fn step(&self, row: Option<u64>, depth: usize) -> Step {
        match self.stack.len() {
            n if row != self.base => Step::Open(n),
            n if depth >= n => Step::Nothing,
            n => Step::Open(n - depth),
        }
    }

    /// A click on a chip: see `step`.
    pub fn go(&mut self, row: Option<u64>, depth: usize) {
        let gone = row.is_some_and(|id| self.find(id).is_none());
        if gone || self.step(row, depth) == Step::Nothing {
            return;
        }
        if row == self.base {
            self.stack.truncate(depth);
        } else {
            self.stack.clear();
            self.base = row;
            self.opened();
        }
        self.changes += 1;
    }

    /// The saved layer in use is the one opened last.
    fn opened(&mut self) {
        let last = self.saved.iter().map(|s| s.opened).max().unwrap_or(0);
        let base = self.base;
        if let Some(s) = self.saved.iter_mut().find(|s| Some(s.id) == base) {
            s.opened = last + 1;
            self.changed.insert(s.id);
        }
    }

    /// What `go` would do, in words.
    pub fn says(&self, row: Option<u64>, depth: usize) -> String {
        let what = match (depth, row) {
            (0, None) => "the base",
            (0, Some(_)) => "this saved layer",
            _ => "this level",
        };
        let above = match row == self.base {
            true => "above it",
            false => "that are open",
        };
        match self.step(row, depth) {
            Step::Nothing => format!("{what} is open"),
            Step::Open(0) => format!("opens {what}"),
            Step::Open(1) if row == self.base => {
                format!("opens {what} and deletes the level above it")
            }
            Step::Open(1) => format!("opens {what} and deletes the level that is open"),
            Step::Open(n) => format!("opens {what} and deletes the {n} levels {above}"),
        }
    }

    /// One level down; the one that was open is deleted. From a saved layer it goes to every task, and the
    /// layer stays saved.
    pub fn down(&mut self) {
        match self.stack.len().checked_sub(1) {
            Some(depth) => self.go(self.base, depth),
            None => self.go(None, 0),
        }
    }

    /// To every task: the levels are deleted, and a saved layer stays saved.
    pub fn base(&mut self) {
        self.go(None, 0);
    }

    /// Takes back the filter of the level `depth`: the level below it is open, and the ones from it on
    /// are deleted.
    pub fn reopen(&mut self, depth: usize) -> Cut {
        let level = self.stack.get(depth.wrapping_sub(1));
        let Some(By::Filter(cut)) = level.map(|l| l.by.clone()) else {
            return Cut::default();
        };
        self.go(self.base, depth - 1);
        cut
    }

    /// Saves the open levels and the filter `cut` over them as one layer, which is the base then. `now` is the
    /// unix time: the layer has its number from it.
    pub fn save(&mut self, cut: Cut, now: u64, input: &Input) -> Result<(), Passing> {
        let mut steps: Vec<Recipe> = self.open_steps().map(Level::recipe).collect();
        steps.push(Level::new(By::Filter(cut)).recipe());
        self.keep(steps, None, now)?;
        self.stack.clear();
        self.count(input);
        Ok(())
    }

    /// Saves the chips `from` to `to` of the row in use as one layer with this name, which is the base then. The
    /// levels above them stay on it, the ones below are left out; a saved layer among them stays saved too.
    pub fn merge(
        &mut self,
        (from, to): (usize, usize),
        name: Option<String>,
        now: u64,
        input: &Input,
    ) -> Result<(), Passing> {
        let base = self.custom().filter(|_| from == 0);
        let base = base.map_or(&[][..], Saved::steps);
        let to = to.min(self.stack.len());
        let levels = &self.stack[from.saturating_sub(1).min(to)..to];
        let steps = base.iter().chain(levels).map(Level::recipe).collect();
        self.keep(steps, name, now)?;
        self.stack.drain(..to);
        self.count(input);
        Ok(())
    }

    fn open_steps(&self) -> impl Iterator<Item = &Level> {
        let base = self.custom().map_or(&[][..], Saved::steps);
        base.iter().chain(&self.stack)
    }

    /// A new saved layer, which is the base now. The sixth pushes out the one that was opened the longest time
    /// ago. No session is kept and no card of a plan: both are gone one day, and their number is another one's.
    fn keep(
        &mut self,
        mut steps: Vec<Recipe>,
        name: Option<String>,
        now: u64,
    ) -> Result<(), Passing> {
        for s in &mut steps {
            s.unfolded.retain(|id| !model::transient(*id));
            if let By::Focus { ids, session } = &mut s.by {
                *session = None;
                ids.retain(|id| !model::transient(*id));
                if ids.is_empty() {
                    return Err(Passing);
                }
            }
        }
        let last = self.saved.iter().map(|s| s.id).max().unwrap_or(0);
        let id = now.max(last + 1);
        let body = Body { name, steps };
        let Some(new) = Saved::of(Record {
            id,
            opened: 0,
            body,
        }) else {
            return Err(Passing);
        };
        self.saved.push(new);
        self.base = Some(id);
        self.opened();
        while self.saved.len() > SAVED {
            let oldest = self.saved.iter().min_by_key(|s| (s.opened, s.id));
            let Some(id) = oldest.map(|s| s.id) else {
                break;
            };
            self.saved.retain(|s| s.id != id);
            self.changed.insert(id);
        }
        self.changes += 1;
        Ok(())
    }

    /// Gives the saved layer `id` another name; None is the chips of its filters.
    pub fn rename(&mut self, id: u64, name: Option<String>) {
        if let Some(s) = self.saved.iter_mut().find(|s| s.id == id) {
            s.name = name;
            self.changed.insert(id);
            self.changes += 1;
        }
    }

    /// Deletes the saved layer `id`; from an open one the page goes to every task.
    pub fn delete(&mut self, id: u64) {
        if self.base == Some(id) {
            self.base();
        }
        self.saved.retain(|s| s.id != id);
        self.changed.insert(id);
        self.changes += 1;
    }

    /// The focus of a session follows it. `now` gives, for the id and the Claude Code session of one,
    /// what it is now with its tasks; None when it is gone, and then its tasks stay in focus alone.
    pub fn follow(&mut self, now: impl Fn(u64, &str) -> Option<(u64, String, BTreeSet<u64>)>) {
        for l in &mut self.stack {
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
    /// above it. A saved layer keeps such a focus: its tasks may come back with their project.
    pub fn refresh(&mut self, input: &Input, now: u64) {
        self.changes += 1;
        let there: HashSet<u64> = input.nodes.iter().map(|t| t.id).collect();
        self.hidden.retain(|id| there.contains(id));
        for l in &mut self.stack {
            l.unfolded.retain(|id| there.contains(id));
            if let By::Focus { ids, .. } = &mut l.by {
                ids.retain(|id| there.contains(id));
            }
        }
        let steps = self.saved.iter_mut().flat_map(|s| &mut s.steps);
        for l in steps.chain(&mut self.stack) {
            if let By::Filter(cut) = &mut l.by {
                *cut = std::mem::take(cut).at(now);
            }
        }
        for s in &mut self.saved {
            s.count(input);
        }
        self.count(input);
    }

    /// Counts the base in use and the levels over it.
    fn count(&mut self, input: &Input) {
        let base = self.base;
        let base = self.saved.iter_mut().find(|s| Some(s.id) == base);
        let Some(base) = base else {
            self.base = None;
            return count(&[], &mut self.stack, input);
        };
        base.count(input);
        if base.steps.iter().any(Level::lost) {
            self.stack.clear();
            self.base = None;
            return;
        }
        count(&base.steps, &mut self.stack, input);
    }

    /// The tasks folded away at the base; they are hidden only there.
    pub fn hidden(&self) -> &BTreeSet<u64> {
        &self.hidden
    }

    /// The same, of another page.
    pub fn hide(&mut self, ids: BTreeSet<u64>) {
        self.hidden = ids;
        self.changes += 1;
    }

    /// Whether the open level, or the base, shows the task.
    pub fn shows(&self, id: u64) -> bool {
        match self.data() {
            Some(set) => set.contains(&id),
            None => !self.hidden.contains(&id),
        }
    }

    /// How much of the cone of the task `id` on the `side` the open level, or the base, shows.
    pub fn cone(&self, id: u64, side: Side, input: &Input) -> Cone {
        let cone = model::half(input, id, side);
        let hidden = cone.iter().filter(|t| !self.shows(**t)).count();
        let held = |t: &&u64| self.top().is_some_and(|l| l.about.contains(t));
        let free = cone.iter().filter(|t| !held(t)).count();
        match (cone.is_empty(), hidden, free) {
            (true, ..) => Cone::Empty,
            (_, 0, 0) => Cone::Held,
            (_, 0, n) => Cone::Open(n),
            (_, n, _) => Cone::Folded(n),
        }
    }

    /// Shows the tasks `ids` in the open level, or at the base, also the ones the level below does not have.
    pub fn unfold(&mut self, ids: &BTreeSet<u64>, input: &Input) {
        self.change(input, |set, base| match base {
            true => set.retain(|id| !ids.contains(id)),
            false => set.extend(ids),
        });
    }

    /// Hides the tasks `ids` there; what the level is about stays.
    pub fn fold(&mut self, ids: &BTreeSet<u64>, input: &Input) {
        self.change(input, |set, base| match base {
            true => set.extend(ids),
            false => set.retain(|id| !ids.contains(id)),
        });
    }

    /// Changes the unfolded tasks of the open level, or the hidden ones of the base of every task (then `f`
    /// gets true). A saved layer in use keeps what is unfolded in it.
    fn change(&mut self, input: &Input, f: impl FnOnce(&mut BTreeSet<u64>, bool)) {
        self.changes += 1;
        let base = self.base;
        if let Some(l) = self.stack.last_mut() {
            f(&mut l.unfolded, false);
        } else if let Some(s) = self.saved.iter_mut().find(|s| Some(s.id) == base) {
            self.changed.insert(s.id);
            let last = s.steps.len() - 1;
            f(&mut s.steps[last].unfolded, false);
        } else {
            return f(&mut self.hidden, true);
        }
        self.count(input);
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

    fn text_cut(q: &str) -> Cut {
        match text(q) {
            By::Filter(cut) => cut,
            By::Focus { .. } => unreachable!(),
        }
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

    /// Focuses the tasks with their cones unfolded.
    fn focus_wide(l: &mut Levels, id: u64) {
        focus(l, &[id]);
        for side in [Side::Left, Side::Right] {
            l.unfold(&model::half(&input(), id, side), &input());
        }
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
        assert_eq!(data(&l), set(&[2]), "only what is shown");
        focus_wide(&mut l, 2);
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
        assert!(l.shown().is_empty());
        // a focus on a filter has only the tasks that passed it
        l.open(By::Filter(bugs()), &input()).unwrap();
        focus(&mut l, &[2]);
        assert_eq!(data(&l), set(&[2]));
        l.base();
        assert!(l.shown().is_empty() && l.top().is_none());
    }

    #[test]
    fn the_levels_are_the_same_in_another_page() {
        let mut l = levels();
        focus_wide(&mut l, 2);
        l.save(bugs(), 100, &input()).unwrap();
        l.open(text("t2"), &input()).unwrap();
        let shown = (l.custom().map(Saved::record), l.recipes());
        let json = serde_json::to_string(&shown).unwrap();
        let (base, stack): (Option<Record>, Vec<Recipe>) = serde_json::from_str(&json).unwrap();
        // the page that opens may have the saved layer already
        for has in [false, true] {
            let mut other = levels();
            if has {
                other.load(l.saved().iter().map(Saved::record).collect());
            }
            other.show(base.clone(), stack.clone());
            other.refresh(&input(), 0);
            assert_eq!((&other.saved, &other.stack), (&l.saved, &l.stack));
            assert_eq!(data(&other), data(&l));
        }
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
        focus_wide(&mut l, 2);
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
    fn a_focus_outside_the_data_starts_again_from_every_task() {
        let mut l = levels();
        focus(&mut l, &[2]);
        focus(&mut l, &[2]);
        assert_eq!(l.shown().len(), 1, "the same focus is no new level");
        focus_wide(&mut l, 2);
        focus(&mut l, &[1]);
        assert_eq!((l.shown().len(), data(&l)), (2, set(&[1])));
        focus(&mut l, &[7]);
        assert_eq!((l.shown().len(), data(&l)), (1, set(&[7])));
        // from a saved layer too, which stays saved
        l.save(Cut::default(), 100, &input()).unwrap();
        focus(&mut l, &[8]);
        assert_eq!((l.shown().len(), data(&l)), (1, set(&[8])));
        assert!(l.custom().is_none() && l.saved().len() == 1);
    }

    fn stack(n: usize) -> Levels {
        let mut l = levels();
        for _ in 0..n {
            l.open(text("t"), &input()).unwrap();
        }
        l
    }

    /// The ids of the saved layers.
    fn ids(l: &Levels) -> Vec<u64> {
        l.saved().iter().map(|s| s.id).collect()
    }

    #[test]
    fn the_picks_are_saved_with_the_levels_they_stand_on() {
        let mut l = levels();
        focus_wide(&mut l, 2);
        l.save(bugs(), 100, &input()).unwrap();
        assert_eq!((data(&l), l.stack().len()), (set(&[2]), 0));
        let s = l.custom().unwrap();
        assert_eq!((s.id, s.steps().len(), &s.name), (100, 2, &None));
        assert!(l.cuts().next().is_none(), "its values are no picks");
        // a level on it works with its tasks, and one more is saved with all of them
        l.open(text("t3"), &input()).unwrap();
        assert_eq!(data(&l), set(&[]));
        l.down();
        l.save(text_cut("t2"), 100, &input()).unwrap();
        assert_eq!(
            ids(&l),
            [100, 101],
            "a number of its own in the same second"
        );
        assert_eq!(
            (l.custom().unwrap().steps().len(), data(&l)),
            (3, set(&[2]))
        );
        // esc goes to every task, and both stay
        l.down();
        assert_eq!((data(&l), l.saved().len()), (None, 2));
        // a new task joins, and a filter fades what is unfolded over it
        let mut next = input();
        next.nodes[0].kind = model::Kind::Bug;
        l.go(Some(100), 0);
        l.refresh(&next, 0);
        assert_eq!(data(&l), set(&[1, 2]));
        l.unfold(&BTreeSet::from([3]), &next);
        assert_eq!(l.top().unwrap().faded, HashSet::from([3]));
        focus(&mut l, &[2]);
        l.unfold(&BTreeSet::from([3]), &next);
        assert_eq!(l.top().unwrap().faded, HashSet::from([3]), "on it too");
    }

    #[test]
    fn a_merge_leaves_out_what_is_below_and_keeps_what_is_above() {
        let mut l = levels();
        focus_wide(&mut l, 2);
        l.open(By::Filter(bugs()), &input()).unwrap();
        l.open(text("t"), &input()).unwrap();
        l.open(text("t2"), &input()).unwrap();
        let name = Some("the bugs".to_string());
        l.merge((2, 3), name.clone(), 100, &input()).unwrap();
        assert_eq!((l.stack().len(), data(&l)), (1, set(&[2])));
        l.down();
        assert_eq!(data(&l), set(&[2, 4, 6, 8]), "the focus is left out");
        assert_eq!(l.custom().unwrap().name, name);
        // the saved layer is one of the merged ones, and stays saved
        l.open(text("t4"), &input()).unwrap();
        l.merge((0, 1), None, 100, &input()).unwrap();
        assert_eq!((data(&l), ids(&l)), (set(&[4]), vec![100, 101]));
        assert_eq!(l.custom().unwrap().steps().len(), 3);
        // another name, and none
        l.rename(101, name.clone());
        assert_eq!(l.custom().unwrap().name, name);
        l.rename(101, None);
        assert_eq!(l.custom().unwrap().name, None);
    }

    #[test]
    fn the_sixth_pushes_out_the_one_opened_longest_ago_and_a_deleted_one_is_gone() {
        let mut l = levels();
        for i in 1..=SAVED as u64 {
            l.base();
            l.save(bugs(), i, &input()).unwrap();
        }
        l.go(Some(1), 0);
        l.take_changed();
        l.save(bugs(), 9, &input()).unwrap();
        assert_eq!(ids(&l), [1, 3, 4, 5, 9]);
        let changed: Vec<_> = l.take_changed();
        let there: Vec<_> = changed.iter().map(|(id, r)| (*id, r.is_some())).collect();
        assert_eq!(there, [(2, false), (9, true)]);
        assert!(l.take_changed().is_empty());
        // the open one goes, with the levels on it
        l.open(text("t2"), &input()).unwrap();
        l.delete(9);
        assert_eq!((data(&l), ids(&l)), (None, vec![1, 3, 4, 5]));
        // another one leaves the levels as they are
        l.open(text("t2"), &input()).unwrap();
        l.delete(3);
        assert_eq!((data(&l), ids(&l)), (set(&[2]), vec![1, 4, 5]));
        assert_eq!(l.take_changed().len(), 2);
    }

    #[test]
    fn a_session_and_a_card_of_a_plan_are_not_saved() {
        let mut next = input();
        let card = (0..).find(|n| model::transient(u64::MAX - n)).unwrap();
        let card = u64::MAX - card;
        next.nodes[7].id = card;
        let mut l = levels();
        let session = Some((9, "c".to_string()));
        l.focus(BTreeSet::from([2, card]), session, &next).unwrap();
        l.save(Cut::default(), 100, &next).unwrap();
        let By::Focus { ids, session } = &l.custom().unwrap().steps()[0].by else {
            panic!("a focus")
        };
        assert_eq!((ids, session), (&BTreeSet::from([2]), &None));
        l.base();
        l.focus(BTreeSet::from([card]), None, &next).unwrap();
        let was = l.clone();
        assert_eq!(l.save(bugs(), 101, &next), Err(Passing));
        assert_eq!(l, was);
    }

    #[test]
    fn a_saved_focus_waits_for_tasks_that_are_gone() {
        let mut l = levels();
        focus(&mut l, &[7]);
        l.merge((1, 1), None, 100, &input()).unwrap();
        let mut less = input();
        less.nodes.retain(|t| t.id != 7);
        l.refresh(&less, 0);
        assert_eq!((data(&l), ids(&l)), (None, vec![100]));
        l.refresh(&input(), 0);
        l.go(Some(100), 0);
        assert_eq!(data(&l), set(&[7]));
    }

    #[test]
    fn a_click_deletes_what_is_above_and_the_hint_says_it() {
        // the rows of every task, of the open saved layer, and of another one
        let make = |open: bool| {
            let mut l = levels();
            for id in [1, 2] {
                l.base();
                l.save(bugs(), id, &input()).unwrap();
            }
            l.go(open.then_some(1), 0);
            for _ in 0..3 {
                l.open(text("t"), &input()).unwrap();
            }
            l
        };
        for open in [false, true] {
            let l = make(open);
            for (row, depth) in [
                (None, 0),
                (Some(1), 0),
                (Some(2), 0),
                (l.base, 1),
                (l.base, 2),
                (l.base, 3),
            ] {
                let (says, mut next) = (l.says(row, depth), l.clone());
                next.go(row, depth);
                assert_eq!(next.base, row);
                assert_eq!(next.stack.len(), depth);
                let gone = 3 - depth;
                let case = format!("{open} {row:?} {depth}: {says}");
                assert_eq!(says.contains("deletes"), gone > 0, "{case}");
                if gone > 1 {
                    assert!(says.contains(&format!("the {gone} levels")), "{case}");
                }
                assert_eq!(says.contains("is open"), next == l && gone == 0, "{case}");
            }
        }
        let mut l = stack(2);
        let was = l.clone();
        l.go(Some(77), 0);
        assert_eq!(l, was, "no such layer");
    }

    #[test]
    fn an_update_counts_every_level_again() {
        let mut l = levels();
        focus_wide(&mut l, 2);
        l.open(By::Filter(bugs()), &input()).unwrap();
        let mut next = input();
        next.edges.push((8, 2));
        l.refresh(&next, 0);
        assert_eq!(data(&l), set(&[2]), "a new blocker is folded");
        next.nodes[0].kind = model::Kind::Bug;
        l.refresh(&next, 0);
        assert_eq!(data(&l), set(&[1, 2]), "it matches now");
        let counts: Vec<String> = l.shown().into_iter().map(Level::count).collect();
        assert_eq!(counts, ["1 of 3", "2"]);
        next.nodes.retain(|t| t.id != 1);
        l.refresh(&next, 0);
        assert_eq!(l.shown()[0].count(), "1 of 2");
        next.nodes.retain(|t| t.id != 2);
        l.refresh(&next, 0);
        assert_eq!(data(&l), None);
        assert!(l.shown().is_empty(), "the focus and what is above it close");
    }

    #[test]
    fn a_cone_is_unfolded_and_folded_whole_and_what_the_level_is_about_stays() {
        let input = input();
        let half = |id, side| model::half(&input, id, side);
        let mut l = levels();
        // the bugs are 2, 4, 6 and 8; 1 is under no filter of the level
        l.open(By::Filter(bugs()), &input).unwrap();
        assert_eq!(l.cone(2, Side::Left, &input), Cone::Folded(1));
        assert_eq!(l.cone(7, Side::Left, &input), Cone::Empty);
        assert_eq!(
            l.cone(4, Side::Right, &input),
            Cone::Folded(1),
            "6 is there"
        );
        l.unfold(&half(2, Side::Left), &input);
        l.unfold(&half(4, Side::Right), &input);
        assert_eq!(data(&l), set(&[1, 2, 4, 5, 6, 8]));
        let top = l.top().unwrap();
        assert_eq!(
            (top.count().as_str(), &top.faded),
            ("4 of 6", &HashSet::from([1, 5]))
        );
        assert_eq!(l.cone(4, Side::Right, &input), Cone::Open(1));
        l.fold(&half(4, Side::Right), &input);
        assert_eq!(data(&l), set(&[1, 2, 4, 6, 8]));
        // the next level has the unfolded ones too, and one that it finds is not faded
        l.open(text("t1"), &input).unwrap();
        assert_eq!(data(&l), set(&[1]));
        assert!(l.top().unwrap().faded.is_empty());
        // a focus fades nothing, and one task that blocks another one of it is held
        l.base();
        focus(&mut l, &[4, 5]);
        l.unfold(&half(4, Side::Right), &input);
        assert!(data(&l) == set(&[4, 5, 6]) && l.top().unwrap().faded.is_empty());
        assert_eq!(l.cone(5, Side::Left, &input), Cone::Held);
    }

    #[test]
    fn a_fold_at_the_base_hides_only_there() {
        let input = input();
        let mut l = levels();
        l.fold(&model::half(&input, 3, Side::Left), &input);
        assert_eq!(l.hidden(), &BTreeSet::from([1, 2]));
        assert_eq!((data(&l), l.shows(1)), (None, false));
        assert_eq!(l.cone(3, Side::Left, &input), Cone::Folded(2));
        l.open(text("t1"), &input).unwrap();
        assert_eq!((data(&l), l.shows(1)), (set(&[1]), true));
        l.base();
        l.unfold(&BTreeSet::from([2]), &input);
        assert_eq!(l.cone(3, Side::Left, &input), Cone::Folded(1));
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
        assert_eq!((l.shown().len(), data(&l)), (1, set(&[2, 7])));
        l.follow(|_, _| None);
        let By::Focus { ids, session } = &l.top().unwrap().by else {
            panic!("a focus")
        };
        assert_eq!((ids.len(), session), (2, &None));
    }
}
