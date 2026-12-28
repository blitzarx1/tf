//! The walk: the keys that go from a picked task along its links. Left and right choose a side (what
//! comes before the task, what comes after it), up and down a link of that side, and a double tap of
//! left or right goes along the link. With several picked tasks tab says which one is the active one,
//! the one the walk goes from.
//!
//! The walk remembers the link it went along, at both of its ends, so a double tap back goes the same
//! way. It forgets when the picks change by anything but the walk itself (`hold`).
//!
//! This module has no page: it is told the time of a key, the links and the order of the picks, and
//! says what is to be done (`Step`). The same keys give the same walk.

use crate::model::Input;
use std::cmp::Ordering;
use std::collections::{BTreeSet, HashMap};

/// Two taps of a key that are not further apart than this are a double tap, in seconds.
pub const DOUBLE_TAP: f64 = 0.4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    /// What blocks the task, and what it came from.
    Before,
    /// What the task blocks, and what came from it.
    After,
}

impl Side {
    fn other(self) -> Side {
        match self {
            Side::Before => Side::After,
            Side::After => Side::Before,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Side(Side),
    Up,
    Down,
    /// Tab, and shift+tab.
    Next,
    Previous,
}

/// What the page has to do after a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Only the look changes, if anything.
    Stay,
    /// Another of the picked tasks is the active one.
    Turn { from: Option<u64>, to: u64 },
    /// The walk went along a link: `to` is the only pick now.
    Go { from: u64, to: u64 },
}

#[derive(Debug, Default)]
pub struct Walk {
    /// The picks the walk goes from: with other ones it starts anew.
    picks: BTreeSet<u64>,
    active: Option<u64>,
    side: Option<Side>,
    chosen: Option<u64>,
    /// The link that was taken last from a task on a side, by the task at its other end.
    memory: HashMap<(u64, Side), u64>,
    /// The last tap of left or right that may become a double one.
    tapped: Option<(Side, f64)>,
}

impl Walk {
    /// The walk goes on while `picks` are the ones it knows; else it forgets everything and starts at
    /// `selected`, when that is one of them.
    pub fn hold(&mut self, picks: &BTreeSet<u64>, selected: Option<u64>) {
        if *picks != self.picks {
            *self = Walk {
                picks: picks.clone(),
                active: selected.filter(|id| picks.contains(id)),
                ..Walk::default()
            };
        }
    }

    /// The task the walk goes from.
    pub fn active(&self) -> Option<u64> {
        self.active
    }

    /// The chosen link as it is drawn: from the task before to the task after.
    pub fn link(&self) -> Option<(u64, u64)> {
        let (active, chosen) = (self.active?, self.chosen?);
        Some(match self.side? {
            Side::Before => (chosen, active),
            Side::After => (active, chosen),
        })
    }

    /// The task at the other end of the chosen link.
    pub fn chosen(&self) -> Option<u64> {
        self.chosen
    }

    /// The key `key` at the time `now`. `order` are the picks as tab goes through them, `links` gives
    /// the tasks one link away from a task on a side, from top to bottom.
    pub fn press(
        &mut self,
        key: Key,
        now: f64,
        order: &[u64],
        links: impl Fn(u64, Side) -> Vec<u64>,
    ) -> Step {
        let tapped = self.tapped.take();
        if let Key::Next | Key::Previous = key {
            return self.turn(key == Key::Next, order);
        }
        let Some(active) = self.active.or(order.first().copied()) else {
            return Step::Stay;
        };
        self.active = Some(active);
        // a link may have gone since it was chosen
        if let (Some(side), Some(chosen)) = (self.side, self.chosen) {
            if !links(active, side).contains(&chosen) {
                self.chosen = None;
            }
        }
        match key {
            Key::Side(side) => {
                if self.side != Some(side) || self.chosen.is_none() {
                    self.choose(active, side, &links);
                }
                let double = tapped.is_some_and(|(s, at)| s == side && now - at <= DOUBLE_TAP);
                match self.chosen.filter(|_| double) {
                    Some(to) => {
                        self.go(active, side, to, &links);
                        return Step::Go { from: active, to };
                    }
                    None => self.tapped = Some((side, now)),
                }
            }
            Key::Up | Key::Down => {
                let Some((side, chosen)) = self.side.zip(self.chosen) else {
                    // no link yet: the first one of a side that has some
                    let before = !links(active, Side::Before).is_empty();
                    let any = if before { Side::Before } else { Side::After };
                    self.choose(active, self.side.unwrap_or(any), &links);
                    return Step::Stay;
                };
                let all = links(active, side);
                let at = all.iter().position(|id| *id == chosen).unwrap_or(0);
                let to = match key {
                    Key::Up => at.saturating_sub(1),
                    _ => (at + 1).min(all.len() - 1),
                };
                self.chosen = Some(all[to]);
            }
            Key::Next | Key::Previous => {}
        }
        Step::Stay
    }

    /// Chooses the side, with the link that was taken there last, else its first one.
    fn choose(&mut self, id: u64, side: Side, links: &impl Fn(u64, Side) -> Vec<u64>) {
        let all = links(id, side);
        let known = self.memory.get(&(id, side)).copied();
        self.side = Some(side);
        self.chosen = known.filter(|to| all.contains(to)).or(all.first().copied());
    }

    fn go(&mut self, from: u64, side: Side, to: u64, links: &impl Fn(u64, Side) -> Vec<u64>) {
        self.memory.insert((from, side), to);
        self.memory.insert((to, side.other()), from);
        self.picks = BTreeSet::from([to]);
        self.active = Some(to);
        self.choose(to, side, links);
    }

    /// The next of the picks is the active one, or the one before, round and round.
    fn turn(&mut self, on: bool, order: &[u64]) -> Step {
        let n = order.len();
        let at = order.iter().position(|id| Some(*id) == self.active);
        let to = match (at, on) {
            _ if n == 0 => return Step::Stay,
            (None, true) => 0,
            (None, false) => n - 1,
            (Some(at), true) => (at + 1) % n,
            (Some(at), false) => (at + n - 1) % n,
        };
        let (from, to) = (self.active, order[to]);
        if from == Some(to) {
            return Step::Stay;
        }
        self.active = Some(to);
        (self.side, self.chosen) = (None, None);
        Step::Turn { from, to }
    }
}

/// The tasks one link away from `id` on `side` that have a place in `at`, from top to bottom. A task
/// that is linked both ways, a question that came from the task it unblocks, stands on the side of
/// the link that blocks.
pub fn links(input: &Input, at: &HashMap<u64, (f32, f32)>, id: u64, side: Side) -> Vec<u64> {
    let far = |links: &[(u64, u64)], side: Side| -> Vec<u64> {
        let ends = links.iter().filter_map(|(a, b)| match side {
            Side::Before => (*b == id).then_some(*a),
            Side::After => (*a == id).then_some(*b),
        });
        ends.filter(|far| *far != id && at.contains_key(far))
            .collect()
    };
    let back = far(&input.edges, side.other());
    let mut out = far(&input.edges, side);
    out.extend(
        far(&input.causes, side)
            .into_iter()
            .filter(|t| !back.contains(t)),
    );
    out.sort_by(|a, b| {
        let y = |id: &u64| at[id].1;
        y(a).total_cmp(&y(b)).then(a.cmp(b))
    });
    out.dedup();
    out
}

/// The picks that have a place in `at` as tab goes through them: along the work, from left to right,
/// and from top to bottom in a column.
pub fn order(picks: &BTreeSet<u64>, at: &HashMap<u64, (f32, f32)>) -> Vec<u64> {
    let mut out: Vec<u64> = picks
        .iter()
        .filter(|id| at.contains_key(id))
        .copied()
        .collect();
    out.sort_by(|a, b| {
        let (p, q) = (at[a], at[b]);
        let place: Ordering = p.0.total_cmp(&q.0).then(p.1.total_cmp(&q.1));
        place.then(a.cmp(b))
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEFT: Key = Key::Side(Side::Before);
    const RIGHT: Key = Key::Side(Side::After);

    /// 1 and 2 block 3, 3 blocks 4 and 5; 6 is a question that came from 3 and unblocks it, 7 came
    /// from 3. 2 stands above 1.
    fn input() -> (Input, HashMap<u64, (f32, f32)>) {
        let json = r#"{"nodes":[],"edges":[[1,3],[2,3],[3,4],[3,5],[6,3],[9,3]],
            "causes":[[3,6],[3,7]]}"#;
        let at = [
            (1, (0.0, 20.0)),
            (2, (0.0, 10.0)),
            (3, (1.0, 0.0)),
            (4, (2.0, 0.0)),
            (5, (2.0, 10.0)),
            (6, (0.0, 30.0)),
            (7, (2.0, 5.0)),
        ];
        (serde_json::from_str(json).unwrap(), HashMap::from(at))
    }

    /// A walk from `picks`, and what a key at a time does to it.
    fn walk(picks: &[u64]) -> (Walk, impl Fn(&mut Walk, Key, f64) -> Step) {
        let (input, at) = input();
        let mut w = Walk::default();
        let picks: BTreeSet<u64> = picks.iter().copied().collect();
        let one = picks.first().copied().filter(|_| picks.len() == 1);
        w.hold(&picks, one);
        let press = move |w: &mut Walk, key: Key, now: f64| {
            let order = order(&w.picks, &at);
            w.press(key, now, &order, |id, side| links(&input, &at, id, side))
        };
        (w, press)
    }

    #[test]
    fn the_links_of_a_side_go_from_top_to_bottom_and_a_pair_is_there_once() {
        let (i, at) = input();
        // 9 is not drawn
        assert_eq!(links(&i, &at, 3, Side::Before), [2, 1, 6]);
        assert_eq!(links(&i, &at, 3, Side::After), [4, 7, 5]);
        assert_eq!(links(&i, &at, 6, Side::After), [3]);
        assert!(links(&i, &at, 6, Side::Before).is_empty());
    }

    #[test]
    fn left_and_right_choose_the_side_up_and_down_the_link() {
        let (mut w, press) = walk(&[3]);
        assert_eq!(press(&mut w, LEFT, 0.0), Step::Stay);
        assert_eq!(w.link(), Some((2, 3)));
        for (key, link) in [
            (Key::Up, (2, 3)),
            (Key::Down, (1, 3)),
            (Key::Down, (6, 3)),
            (Key::Down, (6, 3)),
            (RIGHT, (3, 4)),
            (Key::Down, (3, 7)),
        ] {
            assert_eq!(press(&mut w, key, 0.1), Step::Stay);
            assert_eq!(w.link(), Some(link), "{key:?}");
        }
        // with no side yet, up and down take the first link there is
        let (mut w, press) = walk(&[1]);
        press(&mut w, Key::Down, 0.0);
        assert_eq!(w.link(), Some((1, 3)));
    }

    #[test]
    fn only_two_quick_taps_of_one_key_go_along_the_link() {
        let (mut w, press) = walk(&[3]);
        for (key, now) in [(RIGHT, 0.0), (RIGHT, 1.0), (LEFT, 1.1), (RIGHT, 1.2)] {
            assert_eq!(press(&mut w, key, now), Step::Stay, "{now}");
        }
        // a key between the two taps is no double tap
        press(&mut w, Key::Down, 1.3);
        assert_eq!(press(&mut w, RIGHT, 1.4), Step::Stay);
        assert_eq!(press(&mut w, RIGHT, 1.6), Step::Go { from: 3, to: 7 });
        // nothing is on that side
        press(&mut w, RIGHT, 3.0);
        assert_eq!(press(&mut w, RIGHT, 3.1), Step::Stay);
        assert_eq!((w.active(), w.link()), (Some(7), None));
    }

    #[test]
    fn the_way_back_and_on_again_is_the_one_that_was_taken() {
        let (mut w, press) = walk(&[1]);
        let twice = |w: &mut Walk, key: Key, now: f64| {
            press(w, key, now);
            press(w, key, now + 0.2)
        };
        assert_eq!(twice(&mut w, RIGHT, 0.0), Step::Go { from: 1, to: 3 });
        press(&mut w, Key::Down, 1.0);
        press(&mut w, Key::Down, 1.1);
        assert_eq!(twice(&mut w, RIGHT, 2.0), Step::Go { from: 3, to: 5 });
        // 2 is the first one before 3, but the walk came from 1
        assert_eq!(twice(&mut w, LEFT, 3.0), Step::Go { from: 5, to: 3 });
        assert_eq!(twice(&mut w, LEFT, 4.0), Step::Go { from: 3, to: 1 });
        assert_eq!(twice(&mut w, RIGHT, 5.0), Step::Go { from: 1, to: 3 });
        assert_eq!(twice(&mut w, RIGHT, 6.0), Step::Go { from: 3, to: 5 });
        // another link wins over the memory
        twice(&mut w, LEFT, 7.0);
        press(&mut w, LEFT, 8.0);
        press(&mut w, Key::Up, 8.1);
        assert_eq!(twice(&mut w, LEFT, 9.0), Step::Go { from: 3, to: 2 });
        // the same picks keep the memory, other ones do not
        w.hold(&BTreeSet::from([2]), Some(2));
        assert!(!w.memory.is_empty());
        w.hold(&BTreeSet::from([3]), Some(3));
        assert!(w.memory.is_empty() && w.link().is_none());
    }

    #[test]
    fn tab_goes_round_the_picks_and_a_walk_leaves_one() {
        let (mut w, press) = walk(&[1, 2, 4]);
        // along the work: 2 stands above 1, 4 is right of both
        for (key, to) in [
            (Key::Next, 2),
            (Key::Next, 1),
            (Key::Next, 4),
            (Key::Next, 2),
            (Key::Previous, 4),
            (Key::Previous, 1),
        ] {
            let from = w.active();
            assert_eq!(press(&mut w, key, 0.0), Step::Turn { from, to });
        }
        press(&mut w, RIGHT, 1.0);
        assert_eq!(press(&mut w, RIGHT, 1.1), Step::Go { from: 1, to: 3 });
        assert_eq!(w.picks, BTreeSet::from([3]));
        // one pick: tab has nowhere to go
        assert_eq!(press(&mut w, Key::Next, 2.0), Step::Stay);
    }
}
